import { create } from 'zustand';

export interface ActiveConversationRun {
  kind: 'feedback' | 'guided';
  contextKey: string;
  requestId: string;
}

interface ConversationRunStore {
  activeByDocumentId: Record<string, ActiveConversationRun>;
  claim: (documentId: string, run: ActiveConversationRun) => boolean;
  release: (documentId: string, requestId: string) => void;
}

export const useConversationRunStore = create<ConversationRunStore>((set) => ({
  activeByDocumentId: {},

  claim: (documentId, run) => {
    let claimed = false;
    set((state) => {
      if (state.activeByDocumentId[documentId]) return state;
      claimed = true;
      return {
        activeByDocumentId: {
          ...state.activeByDocumentId,
          [documentId]: run,
        },
      };
    });
    return claimed;
  },

  release: (documentId, requestId) => set((state) => {
    if (state.activeByDocumentId[documentId]?.requestId !== requestId) return state;
    const activeByDocumentId = { ...state.activeByDocumentId };
    delete activeByDocumentId[documentId];
    return { activeByDocumentId };
  }),
}));
