import { create } from 'zustand';
import type { WorkspacePanelUiState } from '../types';

function defaultPanelState(): WorkspacePanelUiState {
  return {
    panelOpen: false,
  };
}

interface WorkspaceStoreState extends WorkspacePanelUiState {
  panelUiStateById: Record<string, WorkspacePanelUiState>;
  openPanel: (documentId: string) => void;
  closePanel: (documentId: string) => void;
  restorePanelUiState: (documentId: string) => WorkspacePanelUiState;
  resetDocumentPanelState: (documentId: string) => void;
  clearActivePanelState: () => void;
  forget: (documentId: string) => void;
}

export const useWorkspaceStore = create<WorkspaceStoreState>((set) => ({
  ...defaultPanelState(),
  panelUiStateById: {},

  openPanel: (documentId) => set((state) => {
    const next = {
      panelOpen: true,
    };

    return {
      ...next,
      panelUiStateById: {
        ...state.panelUiStateById,
        [documentId]: next,
      },
    };
  }),

  closePanel: (documentId) => set((state) => {
    const existing = state.panelUiStateById[documentId] ?? defaultPanelState();
    const next = { ...existing, panelOpen: false };

    return {
      ...next,
      panelUiStateById: {
        ...state.panelUiStateById,
        [documentId]: next,
      },
    };
  }),

  restorePanelUiState: (documentId) => {
    let restored = defaultPanelState();
    set((state) => {
      restored = state.panelUiStateById[documentId] ?? defaultPanelState();
      return {
        ...restored,
        panelUiStateById: state.panelUiStateById[documentId]
          ? state.panelUiStateById
          : {
              ...state.panelUiStateById,
              [documentId]: restored,
            },
      };
    });
    return restored;
  },

  resetDocumentPanelState: (documentId) => set((state) => {
    const next = defaultPanelState();
    return {
      ...next,
      panelUiStateById: {
        ...state.panelUiStateById,
        [documentId]: next,
      },
    };
  }),

  clearActivePanelState: () => set(defaultPanelState()),
  forget: (documentId) => set((state) => {
    const panelUiStateById = { ...state.panelUiStateById };
    delete panelUiStateById[documentId];
    return { panelUiStateById };
  }),
}));
