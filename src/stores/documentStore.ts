import { create } from 'zustand';
import type { DocumentListItem, ParagraphReference } from '../types';
import type { DocumentRevision } from '../types/guided';

type DocumentTitleUpdate = Pick<DocumentListItem, 'id' | 'title'>;

function replaceDocumentInPlace(docs: DocumentListItem[], nextDoc: DocumentTitleUpdate): DocumentListItem[] {
  const index = docs.findIndex((entry) => entry.branches.some((branch) => branch.id === nextDoc.id));
  if (index === -1) {
    return docs;
  }

  const nextDocs = [...docs];
  const idea = nextDocs[index];
  nextDocs[index] = {
    ...idea,
    title: nextDoc.title,
    branches: idea.branches.map((branch) => ({ ...branch, title: nextDoc.title })),
  };
  return nextDocs;
}

function replaceBranchLabel(
  docs: DocumentListItem[],
  documentId: string,
  label: string | null,
): DocumentListItem[] {
  const index = docs.findIndex((idea) => idea.branches.some((branch) => branch.id === documentId));
  if (index === -1) return docs;

  const nextDocs = [...docs];
  const idea = nextDocs[index];
  nextDocs[index] = {
    ...idea,
    branches: idea.branches.map((branch) => (
      branch.id === documentId ? { ...branch, label } : branch
    )),
  };
  return nextDocs;
}

interface DocumentState {
  currentDocumentId: string | null;
  currentTitle: string;
  documentList: DocumentListItem[];
  draftVersion: number;
  savedDraftVersion: number;
  pendingSaveAction: (() => Promise<void>) | null;
  unsavedDocumentId: string | null;
  mutatingDocumentId: string | null;
  editorBridge: {
    documentId: string;
    apply: (document: DocumentRevision) => void;
    lock: (locked: boolean) => void;
    readSource: () => Pick<DocumentRevision, 'title' | 'content'> | null;
    revealParagraphReference: (reference: ParagraphReference) => boolean;
  } | null;

  setCurrentDocument: (id: string | null, title?: string) => void;
  setCurrentTitle: (title: string) => void;
  setDocumentList: (docs: DocumentListItem[]) => void;
  upsertDocument: (doc: DocumentTitleUpdate) => void;
  updateBranchLabel: (documentId: string, label: string | null) => void;
  registerPendingSave: (action: (() => Promise<void>) | null) => void;
  flushPendingSave: () => Promise<void>;
  bumpDraftVersion: () => void;
  markDraftSaved: (documentId: string) => void;
  markUnsaved: (documentId: string) => void;
  registerEditorBridge: (bridge: DocumentState['editorBridge']) => void;
  setMutation: (documentId: string | null) => void;
  applyRevision: (documentId: string, document: DocumentRevision) => void;
  revealParagraphReference: (documentId: string, reference: ParagraphReference) => boolean;
}

export const useDocumentStore = create<DocumentState>((set, get) => ({
  currentDocumentId: null,
  currentTitle: '',
  documentList: [],
  draftVersion: 0,
  savedDraftVersion: 0,
  pendingSaveAction: null,
  unsavedDocumentId: null,
  mutatingDocumentId: null,
  editorBridge: null,

  setCurrentDocument: (id, title) => set({
    currentDocumentId: id,
    currentTitle: title ?? '',
    draftVersion: 0,
    savedDraftVersion: 0,
    unsavedDocumentId: null,
  }),

  setCurrentTitle: (title) => set({ currentTitle: title }),
  setDocumentList: (docs) => set({ documentList: [...docs] }),
  upsertDocument: (doc) => set((state) => ({
    documentList: replaceDocumentInPlace(state.documentList, doc),
  })),
  updateBranchLabel: (documentId, label) => set((state) => ({
    documentList: replaceBranchLabel(state.documentList, documentId, label),
  })),
  registerPendingSave: (action) => set({ pendingSaveAction: action }),
  registerEditorBridge: (editorBridge) => set({ editorBridge }),
  markUnsaved: (documentId) => set({ unsavedDocumentId: documentId }),
  setMutation: (documentId) => {
    const bridge = get().editorBridge;
    if (bridge) bridge.lock(bridge.documentId === documentId);
    set({ mutatingDocumentId: documentId });
  },
  applyRevision: (documentId, document) => {
    const bridge = get().editorBridge;
    if (bridge?.documentId === documentId) bridge.apply(document);
    set((state) => ({
      documentList: replaceDocumentInPlace(state.documentList, { id: documentId, title: document.title }),
      ...(state.currentDocumentId === documentId ? {
        currentTitle: document.title,
        unsavedDocumentId: null,
        savedDraftVersion: state.savedDraftVersion + 1,
      } : {}),
    }));
  },
  revealParagraphReference: (documentId, reference) => {
    const bridge = get().editorBridge;
    return bridge?.documentId === documentId
      ? bridge.revealParagraphReference(reference)
      : false;
  },
  flushPendingSave: async () => {
    const action = get().pendingSaveAction;
    if (action) {
      await action();
    }
  },
  bumpDraftVersion: () => set((state) => ({ draftVersion: state.draftVersion + 1 })),
  markDraftSaved: (documentId) => set((state) => (
    state.currentDocumentId === documentId
      ? { savedDraftVersion: state.savedDraftVersion + 1 }
      : state
  )),
}));
