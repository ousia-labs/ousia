import { create } from 'zustand';
import { v4 as uuidv4 } from 'uuid';
import { analysisService } from '../services/analysisService';
import type {
  AnalysisConversationContext,
  AnalysisConversationMessage,
  AnalysisConversationState,
  AnalysisProgress,
  AnalysisSnapshot,
  FeedbackItem,
  FeedbackStatus,
} from '../types';
import { useWorkspaceStore } from './workspaceStore';
import { useDocumentStore } from './documentStore';
import { useGuidedStore } from './guidedStore';
import { useConversationRunStore } from './conversationRunStore';
import { useSettingsStore } from './settingsStore';
import { settingsService } from '../services/settingsService';
import { resolveAnalysisSettingsTarget, type AnalysisSettingsTarget } from '../settings/analysisPrerequisite';

export type AnalysisSelection =
  | { kind: 'overview' }
  | { kind: 'feedback'; feedbackId: string }
  | null;

interface AnalysisDocumentUiState {
  snapshot: AnalysisSnapshot | null;
  loading: boolean;
  loadError: string | null;
  checkingPrerequisite: boolean;
  refreshing: boolean;
  cancelling: boolean;
  activeRunId?: string;
  progress: AnalysisProgress | null;
  error: string | null;
  selection: AnalysisSelection;
  draftInputByContext: Record<string, string>;
  conversationByContext: Record<string, AnalysisConversationState>;
  conversationLoadingByContext: Record<string, boolean>;
  conversationRunByContext: Record<string, AnalysisConversationRun>;
  conversationErrorByContext: Record<string, string | null>;
  updatingFeedbackIds: string[];
}

interface AnalysisConversationRun {
  requestId: string;
  cancelling: boolean;
}

interface AnalysisStoreState {
  byDocumentId: Record<string, AnalysisDocumentUiState>;
  loadSnapshot: (documentId: string) => Promise<void>;
  requestAnalysis: (documentId: string) => Promise<AnalysisSettingsTarget | 'confirm' | null>;
  refreshSnapshot: (documentId: string) => Promise<AnalysisSnapshot | undefined>;
  cancelAnalysis: (documentId: string) => Promise<void>;
  receiveProgress: (progress: AnalysisProgress) => void;
  setFeedbackStatus: (
    documentId: string,
    feedbackId: string,
    status: FeedbackStatus,
  ) => Promise<void>;
  selectOverview: (documentId: string) => void;
  selectFeedbackSurface: (documentId: string) => void;
  selectFeedback: (documentId: string, feedbackId?: string) => void;
  markOverviewRevealed: (documentId: string, snapshotId: string) => Promise<void>;
  markConversationMessageRevealed: (
    documentId: string,
    contextKey: string,
    conversationId: string,
    messageId: string,
  ) => Promise<void>;
  setDraftInput: (documentId: string, contextKey: string, value: string) => void;
  loadConversation: (
    documentId: string,
    snapshotId: string,
    context: AnalysisConversationContext,
  ) => Promise<void>;
  continueConversation: (
    documentId: string,
    snapshotId: string,
    context: AnalysisConversationContext,
    message: string,
  ) => Promise<void>;
  cancelConversation: (documentId: string, contextKey?: string) => Promise<void>;
  forget: (documentId: string) => void;
}

const snapshotLoads = new Map<string, Promise<void>>();
const conversationLoads = new Map<string, Promise<void>>();
const conversationRequests = new Map<string, { requestId: string; request: Promise<void> }>();
const progressClearTimers = new Map<string, ReturnType<typeof setTimeout>>();
const deletedDocuments = new Set<string>();

export function analysisContextKey(context: AnalysisConversationContext): string {
  return context.kind === 'perspective'
    ? `perspective:${context.perspective}`
    : `feedback:${context.feedbackId}`;
}

export function feedbackConversationContext(item: FeedbackItem): AnalysisConversationContext {
  if (item.layer === 'document' && item.documentKind) {
    return { kind: 'perspective', perspective: item.documentKind };
  }
  if (item.layer === 'cause' && item.cause) {
    return { kind: 'perspective', perspective: item.cause };
  }
  return { kind: 'feedback', feedbackId: item.id };
}

function primaryFeedback(snapshot: AnalysisSnapshot | null): FeedbackItem | undefined {
  const active = [...(snapshot?.feedbackItems ?? [])]
    .filter((item) => item.status === 'active')
    .sort((left, right) => left.rank - right.rank);
  return active.find((item) => item.layer === 'document' && item.documentKind === 'coherence')
    ?? active[0];
}

function selectedPerspectiveFeedbackId(
  previousSnapshot: AnalysisSnapshot | null,
  selectedFeedbackId: string | undefined,
  nextSnapshot: AnalysisSnapshot | null,
): string | undefined {
  const selected = previousSnapshot?.feedbackItems.find((item) => item.id === selectedFeedbackId);
  const context = selected ? feedbackConversationContext(selected) : undefined;
  if (context?.kind !== 'perspective') return undefined;
  return nextSnapshot?.feedbackItems.find((item) => {
    const nextContext = feedbackConversationContext(item);
    return nextContext.kind === 'perspective'
      && nextContext.perspective === context.perspective;
  })?.id;
}

export function emptyAnalysisDocumentState(): AnalysisDocumentUiState {
  return {
    snapshot: null,
    selection: null,
    loading: true,
    loadError: null,
    checkingPrerequisite: false,
    refreshing: false,
    cancelling: false,
    progress: null,
    error: null,
    draftInputByContext: {},
    conversationByContext: {},
    conversationLoadingByContext: {},
    conversationRunByContext: {},
    conversationErrorByContext: {},
    updatingFeedbackIds: [],
  };
}

function selectionForSnapshot(
  current: AnalysisDocumentUiState,
  snapshot: AnalysisSnapshot | null,
): AnalysisSelection {
  if (snapshot?.overview) return { kind: 'overview' };
  const previousId = current.selection?.kind === 'feedback' ? current.selection.feedbackId : undefined;
  const matchingId = selectedPerspectiveFeedbackId(current.snapshot, previousId, snapshot);
  const active = [...(snapshot?.feedbackItems ?? [])]
    .filter((item) => item.status === 'active').sort((a, b) => a.rank - b.rank);
  const selected = active.find((item) => item.id === matchingId) ?? primaryFeedback(snapshot);
  return selected ? { kind: 'feedback', feedbackId: selected.id } : null;
}

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function updateDocument(
  state: AnalysisStoreState,
  documentId: string,
  update: (current: AnalysisDocumentUiState) => AnalysisDocumentUiState,
) {
  if (deletedDocuments.has(documentId)) return {};
  const current = state.byDocumentId[documentId] ?? emptyAnalysisDocumentState();
  return {
    byDocumentId: {
      ...state.byDocumentId,
      [documentId]: update(current),
    },
  };
}

export const useAnalysisStore = create<AnalysisStoreState>((set, get) => ({
  byDocumentId: {},
  forget: (documentId) => {
    deletedDocuments.add(documentId);
    const timer = progressClearTimers.get(documentId);
    if (timer) clearTimeout(timer);
    progressClearTimers.delete(documentId);
    set((state) => {
      const byDocumentId = { ...state.byDocumentId };
      delete byDocumentId[documentId];
      return { byDocumentId };
    });
  },

  loadSnapshot: async (documentId) => {
    if (deletedDocuments.has(documentId) || get().byDocumentId[documentId]?.refreshing) return;
    const existing = snapshotLoads.get(documentId);
    if (existing) {
      return existing;
    }
    const request = (async () => {
      const previousSnapshotId = get().byDocumentId[documentId]?.snapshot?.id;
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current,
        loading: true,
        loadError: null,
      })));
      try {
        const snapshot = await analysisService.loadSnapshot(documentId);
        const current = get().byDocumentId[documentId];
        if (!current || current.refreshing || current.snapshot?.id !== previousSnapshotId) return;
        set((state) => updateDocument(state, documentId, (current) => {
          const snapshotChanged = current.snapshot?.id !== snapshot?.id;
          return {
            ...current,
            snapshot: snapshot && !snapshotChanged && current.snapshot?.overviewRevealed
              ? { ...snapshot, overviewRevealed: true } : snapshot,
            selection: snapshotChanged ? selectionForSnapshot(current, snapshot) : current.selection,
            loading: false,
            loadError: null,
            conversationByContext: snapshotChanged ? {} : current.conversationByContext,
            conversationRunByContext: snapshotChanged ? {} : current.conversationRunByContext,
            conversationErrorByContext: snapshotChanged ? {} : current.conversationErrorByContext,
          };
        }));
        const first = primaryFeedback(snapshot);
        if (snapshot && first) {
          await get().loadConversation(
            documentId,
            snapshot.id,
            feedbackConversationContext(first),
          );
        }
      } catch (error) {
        const current = get().byDocumentId[documentId];
        if (!current || current.refreshing || current.snapshot?.id !== previousSnapshotId) return;
        set((state) => updateDocument(state, documentId, (current) => ({
          ...current,
          loading: false,
          loadError: errorMessage(error),
        })));
      }
    })().finally(() => snapshotLoads.delete(documentId));
    snapshotLoads.set(documentId, request);
    return request;
  },

  requestAnalysis: async (documentId) => {
    const current = get().byDocumentId[documentId];
    if (!current || current.loading || (!current.snapshot && current.loadError) || current.refreshing
      || current.checkingPrerequisite
      || useDocumentStore.getState().currentDocumentId !== documentId) return null;
    set((state) => updateDocument(state, documentId, (entry) => ({ ...entry, checkingPrerequisite: true })));
    try {
      let target: AnalysisSettingsTarget | null = null;
      try {
        target = resolveAnalysisSettingsTarget(await settingsService.getInferenceState());
      } catch { /* Let the analysis path report unexpected provider failures. */ }
      if (useDocumentStore.getState().currentDocumentId !== documentId) return null;
      if (target) return target;
      if (get().byDocumentId[documentId]?.snapshot?.isCurrent) return 'confirm';
      void get().refreshSnapshot(documentId);
      return null;
    } finally {
      if (get().byDocumentId[documentId]) {
        set((state) => updateDocument(state, documentId, (entry) => ({ ...entry, checkingPrerequisite: false })));
      }
    }
  },

  refreshSnapshot: async (documentId) => {
    if (deletedDocuments.has(documentId)) return;
    const current = get().byDocumentId[documentId];
    if (current?.refreshing) return;
    const existingTimer = progressClearTimers.get(documentId);
    if (existingTimer) {
      clearTimeout(existingTimer);
      progressClearTimers.delete(documentId);
    }
    const runId = uuidv4();
    set((state) => updateDocument(state, documentId, (entry) => ({
      ...entry,
      refreshing: true,
      cancelling: false,
      activeRunId: runId,
      progress: null,
      error: null,
      loadError: null,
    })));
    try {
      await useGuidedStore.getState().cancel(documentId);
      await get().cancelConversation(documentId);
      await useDocumentStore.getState().flushPendingSave();
      if (get().byDocumentId[documentId]?.activeRunId !== runId) return;
      if (get().byDocumentId[documentId]?.cancelling) {
        set((state) => updateDocument(state, documentId, (entry) => entry.activeRunId === runId ? {
          ...entry, refreshing: false, cancelling: false, activeRunId: undefined, progress: null,
        } : entry));
        return;
      }
      const snapshot = await analysisService.refreshSnapshot(documentId, runId);
      if (get().byDocumentId[documentId]?.activeRunId !== runId) return;
      if (!snapshot) {
        set((state) => updateDocument(state, documentId, (entry) => ({
          ...entry, loading: false, refreshing: false, cancelling: false,
          activeRunId: undefined, progress: null, error: null,
        })));
        return;
      }
      set((state) => updateDocument(state, documentId, (entry) => ({
        ...entry,
        snapshot,
        selection: selectionForSnapshot(entry, snapshot),
        loading: false,
        refreshing: true,
        cancelling: false,
        error: null,
        conversationByContext: {},
        conversationLoadingByContext: {},
        conversationRunByContext: {},
        conversationErrorByContext: {},
      })));
      const first = primaryFeedback(snapshot);
      if (first) {
        await get().loadConversation(
          documentId,
          snapshot.id,
          feedbackConversationContext(first),
        );
      }
      if (useDocumentStore.getState().currentDocumentId === documentId
        && useSettingsStore.getState().workingMode === 'guided') {
        get().selectFeedbackSurface(documentId);
        await useGuidedStore.getState().start(documentId, snapshot.id);
      }
      if (get().byDocumentId[documentId]?.activeRunId !== runId) return;
      if ((snapshot.overview || !current?.snapshot)
        && useDocumentStore.getState().currentDocumentId === documentId) {
        useWorkspaceStore.getState().openPanel(documentId);
      }
      const timer = setTimeout(() => {
        progressClearTimers.delete(documentId);
        set((state) => updateDocument(state, documentId, (entry) => (
          entry.activeRunId === runId
            ? {
                ...entry,
                refreshing: false,
                cancelling: false,
                activeRunId: undefined,
                progress: null,
              }
            : entry
        )));
      }, 700);
      progressClearTimers.set(documentId, timer);
      return snapshot;
    } catch (error) {
      if (get().byDocumentId[documentId]?.activeRunId !== runId) return;
      set((state) => updateDocument(state, documentId, (entry) => ({
        ...entry,
        loading: false,
        refreshing: false,
        cancelling: false,
        activeRunId: undefined,
        progress: null,
        error: errorMessage(error),
      })));
    }
  },

  cancelAnalysis: async (documentId) => {
    const current = get().byDocumentId[documentId];
    const runId = current?.activeRunId;
    if (!current?.refreshing || current.cancelling || !runId) return;
    set((state) => updateDocument(state, documentId, (entry) => ({ ...entry, cancelling: true })));
    try {
      await analysisService.cancelAnalysis(documentId, runId);
      // The refresh response acknowledges that inference has actually stopped.
    } catch (error) {
      set((state) => updateDocument(state, documentId, (entry) => entry.activeRunId === runId ? {
        ...entry, cancelling: false, error: errorMessage(error),
      } : entry));
    }
  },

  receiveProgress: (progress) => {
    set((state) => updateDocument(state, progress.documentId, (entry) => {
      if (entry.activeRunId !== progress.runId || entry.cancelling) return entry;
      return {
        ...entry,
        progress,
      };
    }));
  },

  setFeedbackStatus: async (documentId, feedbackId, status) => {
    set((state) => updateDocument(state, documentId, (current) => ({
      ...current,
      error: null,
      updatingFeedbackIds: [...new Set([...current.updatingFeedbackIds, feedbackId])],
    })));
    try {
      const updated = await analysisService.setFeedbackStatus(feedbackId, status);
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current,
        snapshot: current.snapshot?.id === updated.snapshotId
          ? {
              ...current.snapshot,
              feedbackItems: current.snapshot.feedbackItems.map((item) => (
                item.id === updated.id ? updated : item
              )),
            }
          : current.snapshot,
        selection: updated.status !== 'active' && current.selection?.kind === 'feedback'
          && current.selection.feedbackId === updated.id
          ? null : current.selection,
      })));
    } catch (error) {
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current,
        error: errorMessage(error),
      })));
    } finally {
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current,
        updatingFeedbackIds: current.updatingFeedbackIds.filter((id) => id !== feedbackId),
      })));
    }
  },

  selectOverview: (documentId) => set((state) => updateDocument(state, documentId, (current) => ({
    ...current,
    selection: current.snapshot?.overview ? { kind: 'overview' } : current.selection,
  }))),

  selectFeedbackSurface: (documentId) => set((state) => (
    updateDocument(state, documentId, (current) => {
      const selectedId = current.selection?.kind === 'feedback'
        ? current.selection.feedbackId
        : undefined;
      const selected = current.snapshot?.feedbackItems.find((item) => (
        item.status === 'active' && item.id === selectedId
      )) ?? primaryFeedback(current.snapshot);
      return {
        ...current,
        selection: selected ? { kind: 'feedback', feedbackId: selected.id } : null,
      };
    })
  )),

  selectFeedback: (documentId, feedbackId) => set((state) => (
    updateDocument(state, documentId, (current) => ({
      ...current,
      selection: feedbackId === undefined ? null
        : current.snapshot?.feedbackItems.some((item) => item.id === feedbackId && item.status === 'active')
          ? { kind: 'feedback', feedbackId } : current.selection,
    }))
  )),

  markOverviewRevealed: async (documentId, snapshotId) => {
    const snapshot = get().byDocumentId[documentId]?.snapshot;
    if (!snapshot?.overview || snapshot.id !== snapshotId || snapshot.overviewRevealed) return;
    set((state) => updateDocument(state, documentId, (current) => ({
      ...current,
      snapshot: { ...snapshot, overviewRevealed: true },
    })));
    try {
      await analysisService.markOverviewRevealed(documentId, snapshotId);
    } catch (error) {
      if (get().byDocumentId[documentId]?.snapshot?.id !== snapshotId) return;
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current, error: errorMessage(error),
      })));
    }
  },

  markConversationMessageRevealed: async (
    documentId,
    contextKey,
    conversationId,
    messageId,
  ) => {
    const conversation = get().byDocumentId[documentId]?.conversationByContext[contextKey];
    if (
      !conversation
      || conversation.id !== conversationId
      || conversation.revealedMessageIds.includes(messageId)
    ) return;

    set((state) => updateDocument(state, documentId, (current) => {
      const currentConversation = current.conversationByContext[contextKey];
      if (!currentConversation || currentConversation.id !== conversationId) return current;
      return {
        ...current,
        conversationByContext: {
          ...current.conversationByContext,
          [contextKey]: {
            ...currentConversation,
            revealedMessageIds: [...currentConversation.revealedMessageIds, messageId],
          },
        },
      };
    }));

    try {
      await analysisService.markConversationMessageRevealed(conversationId, messageId);
    } catch (error) {
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current,
        conversationErrorByContext: {
          ...current.conversationErrorByContext,
          [contextKey]: errorMessage(error),
        },
      })));
    }
  },

  setDraftInput: (documentId, contextKey, value) => set((state) => (
    updateDocument(state, documentId, (current) => ({
      ...current,
      draftInputByContext: { ...current.draftInputByContext, [contextKey]: value },
    }))
  )),

  loadConversation: async (documentId, snapshotId, context) => {
    const contextKey = analysisContextKey(context);
    const requestKey = `${documentId}:${snapshotId}:${contextKey}`;
    if (get().byDocumentId[documentId]?.conversationByContext[contextKey]) return;
    const existing = conversationLoads.get(requestKey);
    if (existing) return existing;
    const request = (async () => {
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current,
        conversationLoadingByContext: { ...current.conversationLoadingByContext, [contextKey]: true },
        conversationErrorByContext: { ...current.conversationErrorByContext, [contextKey]: null },
      })));
      try {
        const conversation = await analysisService.loadConversation(documentId, snapshotId, context);
        const latest = get().byDocumentId[documentId]?.snapshot;
        if (latest?.id !== snapshotId) return;
        set((state) => updateDocument(state, documentId, (current) => ({
          ...current,
          conversationByContext: { ...current.conversationByContext, [contextKey]: conversation },
        })));
      } catch (error) {
        set((state) => updateDocument(state, documentId, (current) => ({
          ...current,
          conversationErrorByContext: {
            ...current.conversationErrorByContext,
            [contextKey]: errorMessage(error),
          },
        })));
      } finally {
        set((state) => updateDocument(state, documentId, (current) => ({
          ...current,
          conversationLoadingByContext: {
            ...current.conversationLoadingByContext,
            [contextKey]: false,
          },
        })));
      }
    })().finally(() => conversationLoads.delete(requestKey));
    conversationLoads.set(requestKey, request);
    return request;
  },

  continueConversation: async (documentId, snapshotId, context, message) => {
    const contextKey = analysisContextKey(context);
    const requestId = uuidv4();
    if (!useConversationRunStore.getState().claim(documentId, {
      kind: 'feedback',
      contextKey,
      requestId,
    })) return;
    const timestamp = new Date().toISOString();
    const optimisticMessage: AnalysisConversationMessage = {
      id: `optimistic:${requestId}`,
      role: 'user',
      origin: 'conversation_turn',
      text: message,
      references: [],
      timestamp,
      snapshotId,
    };
    set((state) => updateDocument(state, documentId, (current) => ({
      ...current,
      conversationRunByContext: {
        ...current.conversationRunByContext,
        [contextKey]: {
          requestId,
          cancelling: false,
        },
      },
      conversationErrorByContext: { ...current.conversationErrorByContext, [contextKey]: null },
      draftInputByContext: { ...current.draftInputByContext, [contextKey]: '' },
      conversationByContext: {
        ...current.conversationByContext,
        [contextKey]: current.conversationByContext[contextKey]
          ? {
              ...current.conversationByContext[contextKey],
              messages: [
                ...current.conversationByContext[contextKey].messages,
                optimisticMessage,
              ],
              updatedAt: timestamp,
            }
          : {
              id: `optimistic:${snapshotId}:${contextKey}`,
              documentId,
              snapshotId,
              context,
              messages: [optimisticMessage],
              revealedMessageIds: [],
              createdAt: timestamp,
              updatedAt: timestamp,
            },
      },
    })));
    const rollback = (failure: string | null) => set((state) => (
      updateDocument(state, documentId, (current) => {
        if (current.conversationRunByContext[contextKey]?.requestId !== requestId) return current;
        const conversation = current.conversationByContext[contextKey];
        const messages = conversation?.messages.filter((entry) => entry.id !== optimisticMessage.id) ?? [];
        const conversationByContext = { ...current.conversationByContext };
        if (conversation?.id.startsWith('optimistic:') && messages.length === 0) {
          delete conversationByContext[contextKey];
        } else if (conversation) {
          conversationByContext[contextKey] = { ...conversation, messages };
        }
        return {
          ...current,
          conversationByContext,
          draftInputByContext: {
            ...current.draftInputByContext,
            [contextKey]: current.draftInputByContext[contextKey]?.trim()
              ? current.draftInputByContext[contextKey]
              : message,
          },
          conversationErrorByContext: {
            ...current.conversationErrorByContext,
            [contextKey]: failure,
          },
        };
      })
    ));
    const request = (async () => {
      try {
        if (useDocumentStore.getState().currentDocumentId === documentId) {
          await useDocumentStore.getState().flushPendingSave();
        }
        const conversation = await analysisService.continueConversation(
          documentId,
          snapshotId,
          context,
          requestId,
          message,
        );
        if (get().byDocumentId[documentId]?.conversationRunByContext[contextKey]?.requestId !== requestId) return;
        if (!conversation) {
          rollback(null);
          return;
        }
        set((state) => updateDocument(state, documentId, (current) => ({
          ...current,
          conversationByContext: { ...current.conversationByContext, [contextKey]: conversation },
          conversationErrorByContext: {
            ...current.conversationErrorByContext,
            [contextKey]: null,
          },
        })));
        await useGuidedStore.getState().load(documentId);
      } catch (error) {
        rollback(errorMessage(error));
      } finally {
        set((state) => updateDocument(state, documentId, (current) => {
          if (current.conversationRunByContext[contextKey]?.requestId !== requestId) return current;
          const conversationRunByContext = { ...current.conversationRunByContext };
          delete conversationRunByContext[contextKey];
          return { ...current, conversationRunByContext };
        }));
        useConversationRunStore.getState().release(documentId, requestId);
        if (conversationRequests.get(documentId)?.requestId === requestId) {
          conversationRequests.delete(documentId);
        }
      }
    })();
    conversationRequests.set(documentId, { requestId, request });
    await request;
  },

  cancelConversation: async (documentId, requestedContextKey) => {
    const runs = get().byDocumentId[documentId]?.conversationRunByContext ?? {};
    const entry = Object.entries(runs).find(([contextKey]) => (
      requestedContextKey === undefined || requestedContextKey === contextKey
    ));
    if (!entry) return;
    const [contextKey, run] = entry;
    if (!run.cancelling) {
      set((state) => updateDocument(state, documentId, (current) => ({
        ...current,
        conversationRunByContext: {
          ...current.conversationRunByContext,
          [contextKey]: { ...run, cancelling: true },
        },
      })));
      try {
        await analysisService.cancelAnalysis(documentId, `feedback:${run.requestId}`);
      } catch (error) {
        set((state) => updateDocument(state, documentId, (current) => ({
          ...current,
          conversationErrorByContext: {
            ...current.conversationErrorByContext,
            [contextKey]: errorMessage(error),
          },
        })));
      }
    }
    const activeRequest = conversationRequests.get(documentId);
    if (activeRequest?.requestId === run.requestId) await activeRequest.request;
  },
}));
