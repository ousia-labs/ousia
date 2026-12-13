import { create } from 'zustand';
import type { WorkspacePanelUiState } from '../types';

const outlineStorageKey = 'ousia:outline-collapsed';

function loadOutlinePreferences(): Record<string, boolean> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(outlineStorageKey) ?? '{}');
    if (!saved || typeof saved !== 'object' || Array.isArray(saved)) return {};
    return Object.fromEntries(Object.entries(saved).filter(([, value]) => typeof value === 'boolean'));
  } catch {
    return {};
  }
}

function saveOutlinePreferences(preferences: Record<string, boolean>) {
  try {
    localStorage.setItem(outlineStorageKey, JSON.stringify(preferences));
  } catch (error) {
    console.warn('Outline preference could not be saved; keeping it for this session.', error);
  }
}

function defaultPanelState(): WorkspacePanelUiState {
  return {
    panelOpen: false,
  };
}

interface WorkspaceStoreState extends WorkspacePanelUiState {
  panelUiStateById: Record<string, WorkspacePanelUiState>;
  outlineCollapsedById: Record<string, boolean>;
  setOutlineCollapsed: (documentId: string, collapsed: boolean) => void;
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
  outlineCollapsedById: loadOutlinePreferences(),

  setOutlineCollapsed: (documentId, collapsed) => set((state) => {
    const outlineCollapsedById = { ...state.outlineCollapsedById, [documentId]: collapsed };
    saveOutlinePreferences(outlineCollapsedById);
    return { outlineCollapsedById };
  }),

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
    const outlineCollapsedById = { ...state.outlineCollapsedById };
    delete panelUiStateById[documentId];
    delete outlineCollapsedById[documentId];
    if (state.outlineCollapsedById[documentId] !== undefined) saveOutlinePreferences(outlineCollapsedById);
    return { panelUiStateById, outlineCollapsedById };
  }),
}));
