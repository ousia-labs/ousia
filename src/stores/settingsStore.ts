import { create } from 'zustand';
import type { WorkingMode } from '../types/settings';
import { settingsService } from '../services/settingsService';
import { useDocumentStore } from './documentStore';

export const useSettingsStore = create<{
  workingMode: WorkingMode;
  changing: boolean;
  selectWorkingMode: (mode: WorkingMode) => void;
  setWorkingMode: (documentId: string, mode: WorkingMode) => Promise<void>;
}>((set, get) => ({
  workingMode: 'feedback',
  changing: false,
  selectWorkingMode: (workingMode) => set({ workingMode, changing: false }),
  setWorkingMode: async (documentId, mode) => {
    if (get().changing || mode === get().workingMode) return;
    set({ changing: true });
    try {
      const workingMode = await settingsService.setWorkingMode(documentId, mode);
      if (useDocumentStore.getState().currentDocumentId === documentId) set({ workingMode });
      useDocumentStore.setState((state) => ({
        documentList: state.documentList.map((idea) => ({
          ...idea,
          branches: idea.branches.map((branch) => (
            branch.id === documentId ? { ...branch, workingMode } : branch
          )),
        })),
      }));
    } finally {
      set({ changing: false });
    }
  },
}));
