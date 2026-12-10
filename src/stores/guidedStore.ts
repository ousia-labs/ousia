import { create } from 'zustand';
import { v4 as uuid } from 'uuid';
import { guidedService } from '../services/guidedService';
import { analysisService } from '../services/analysisService';
import { useDocumentStore } from './documentStore';
import { useSettingsStore } from './settingsStore';
import { useConversationRunStore } from './conversationRunStore';
import type { GuidedState, RevisionAction } from '../types/guided';
import { latestReviewId } from '../draft/revisionReview';

interface Entry {
  state: GuidedState | null;
  loading: boolean;
  error: string | null;
  input: string;
  pendingInput: string | null;
  runId: string | null;
  cancelling: boolean;
  changing: boolean;
  reviewId: string | null;
  retry: { snapshotId: string; input: string; requestId: string } | null;
}

const empty = (): Entry => ({ state: null, loading: false, error: null, input: '', pendingInput: null,
  runId: null, cancelling: false, changing: false, reviewId: null, retry: null });
const requests = new Map<string, Promise<void>>();
const loads = new Map<string, number>();
const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);

interface GuidedStore {
  byDocumentId: Record<string, Entry>;
  load: (id: string) => Promise<void>;
  start: (id: string, snapshotId: string) => Promise<void>;
  send: (id: string, snapshotId: string) => Promise<void>;
  cancel: (id: string) => Promise<void>;
  revise: (id: string, proposalId: string, action: RevisionAction) => Promise<void>;
  setInput: (id: string, input: string) => void;
  review: (id: string, proposalId: string | null) => void;
  reveal: (id: string, messageId: string) => Promise<void>;
  forget: (id: string) => void;
}

function mergeState(previous: GuidedState | null, next: GuidedState): GuidedState {
  if (previous?.conversation?.id !== next.conversation?.id || !next.conversation) return next;
  return { ...next, conversation: { ...next.conversation,
    revealedMessageIds: [...new Set([...next.conversation.revealedMessageIds,
      ...(previous?.conversation?.revealedMessageIds ?? [])])],
  } };
}

export const useGuidedStore = create<GuidedStore>((set, get) => {
  const update = (id: string, change: (entry: Entry) => Entry) => set((store) => ({
    byDocumentId: { ...store.byDocumentId, [id]: change(store.byDocumentId[id] ?? empty()) },
  }));
  const invalidateLoads = (id: string) => loads.set(id, (loads.get(id) ?? 0) + 1);
  return {
    byDocumentId: {},
    setInput: (id, input) => update(id, (entry) => ({ ...entry, input })),
    review: (id, reviewId) => update(id, (entry) => ({ ...entry, reviewId })),
    load: async (id) => {
      if (get().byDocumentId[id]?.runId || get().byDocumentId[id]?.changing) return;
      invalidateLoads(id);
      const version = loads.get(id);
      update(id, (entry) => ({ ...entry, loading: true }));
      try {
        const state = await guidedService.load(id);
        if (loads.get(id) !== version) return;
        const reviewId = latestReviewId(state);
        update(id, (entry) => ({
          ...entry,
          state: mergeState(entry.state, state),
          loading: false,
          error: null,
          reviewId,
        }));
      } catch (error) {
        if (loads.get(id) === version) update(id, (entry) => ({ ...entry, loading: false, error: errorText(error) }));
      }
    },
    start: async (id, snapshotId) => {
      if (useSettingsStore.getState().workingMode !== 'guided') return;
      invalidateLoads(id);
      const version = loads.get(id);
      try {
        const state = await guidedService.prepare(id, snapshotId);
        if (loads.get(id) !== version) return;
        update(id, (entry) => ({ ...entry, state: mergeState(entry.state, state), loading: false, reviewId: latestReviewId(state) }));
      } catch (error) {
        if (loads.get(id) === version) update(id, (entry) => ({ ...entry, loading: false, error: errorText(error) }));
      }
    },
    send: async (id, snapshotId) => {
      const entry = get().byDocumentId[id];
      const input = entry?.input.trim() ?? '';
      if (entry?.runId || entry?.changing || !input
        || useSettingsStore.getState().workingMode !== 'guided') return;
      const runId = entry?.retry?.snapshotId === snapshotId && entry.retry.input === input
        ? entry.retry.requestId : uuid();
      if (!useConversationRunStore.getState().claim(id, {
        kind: 'guided',
        contextKey: 'guided',
        requestId: runId,
      })) return;
      invalidateLoads(id);
      update(id, (entry) => ({ ...entry, runId, cancelling: false, error: null, pendingInput: input,
        input: '', loading: false,
        retry: { snapshotId, input, requestId: runId } }));
      const request = (async () => {
        try {
          if (useDocumentStore.getState().currentDocumentId === id) await useDocumentStore.getState().flushPendingSave();
          const state = await guidedService.turn(id, snapshotId, runId, input);
          if (get().byDocumentId[id]?.runId !== runId) return;
          if (!state) {
            update(id, (entry) => ({ ...entry, retry: null,
              input: input && !entry.input.trim() ? input : entry.input }));
            return;
          }
          update(id, (entry) => ({ ...entry, state: mergeState(entry.state, state), retry: null,
            reviewId: latestReviewId(state),
          }));
        } catch (error) {
          if (get().byDocumentId[id]?.runId === runId) update(id, (entry) => ({
            ...entry,
            error: errorText(error),
            input: input && !entry.input.trim() ? input : entry.input,
          }));
        } finally {
          if (get().byDocumentId[id]?.runId === runId) update(id, (entry) => ({ ...entry,
            runId: null, cancelling: false, pendingInput: null }));
          useConversationRunStore.getState().release(id, runId);
          requests.delete(id);
        }
      })();
      requests.set(id, request);
      await request;
    },
    cancel: async (id) => {
      const runId = get().byDocumentId[id]?.runId;
      if (!runId) return;
      update(id, (entry) => ({ ...entry, cancelling: true }));
      try {
        await analysisService.cancelAnalysis(id, `guided:${runId}`);
        await requests.get(id);
      } catch (error) {
        update(id, (entry) => ({ ...entry, error: errorText(error), cancelling: false }));
        throw error;
      }
    },
    revise: async (id, proposalId, action) => {
      if (get().byDocumentId[id]?.changing || get().byDocumentId[id]?.runId
        || useConversationRunStore.getState().activeByDocumentId[id]
        || useDocumentStore.getState().mutatingDocumentId) return;
      invalidateLoads(id);
      update(id, (entry) => ({ ...entry, changing: true, loading: false, error: null }));
      const documents = useDocumentStore.getState();
      documents.setMutation(id);
      try {
        if (documents.currentDocumentId === id) await documents.flushPendingSave();
        const state = await guidedService.revise(id, proposalId, action);
        update(id, (entry) => ({ ...entry, state: mergeState(entry.state, state), reviewId: latestReviewId(state) }));
        if (action !== 'reject') documents.applyRevision(id, state.document);
      } catch (error) {
        update(id, (entry) => ({ ...entry, error: errorText(error) }));
      } finally {
        documents.setMutation(null);
        update(id, (entry) => ({ ...entry, changing: false }));
      }
    },
    reveal: async (id, messageId) => {
      const state = get().byDocumentId[id]?.state;
      const conversation = state?.conversation;
      if (!conversation || conversation.revealedMessageIds.includes(messageId)) return;
      update(id, (entry) => ({ ...entry, state: { ...state, conversation: { ...conversation,
        revealedMessageIds: [...conversation.revealedMessageIds, messageId] } } }));
      try { await guidedService.reveal(id, messageId); }
      catch (error) { console.error('Failed to save guided message reveal:', error); }
    },
    forget: (id) => {
      invalidateLoads(id);
      set((store) => {
        const byDocumentId = { ...store.byDocumentId };
        delete byDocumentId[id];
        return { byDocumentId };
      });
    },
  };
});
