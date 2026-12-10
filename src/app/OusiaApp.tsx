import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { currentUiLocale } from '../i18n';
import { importCatalogs } from '../i18n/importCatalogs';
import { v4 as uuidv4 } from 'uuid';
import { toast } from 'sonner';
import { useTranslation } from 'react-i18next';
import {
  CreateBranchDialog,
  CreateDocumentDialog,
  DeleteDocumentDialog,
  DraftSidebar,
  Editor,
  ExportDocumentDialog,
  ExportErrorDialog,
} from '../draft';
import { SettingsDialog, type AnalysisSettingsTarget } from '../settings';
import { analysisService } from '../services/analysisService';
import { documentService } from '../services/documentService';
import { useAnalysisStore } from '../stores/analysisStore';
import { useDocumentStore } from '../stores/documentStore';
import { useWorkspaceStore } from '../stores/workspaceStore';
import type { BranchDeletionResult, DocumentBranchListItem, DocumentListItem, ExportFormat } from '../types';
import { branchSubtreeIds, canCreateBranch } from '../draft/branchTree';
import { AppShell } from './AppShell';
import { Layout } from './Layout';
import { DocumentWorkspace } from './DocumentWorkspace';
import { Toaster } from '../components/ui/sonner';
import { useSettingsStore } from '../stores/settingsStore';
import { useGuidedStore } from '../stores/guidedStore';
import { useSidebarOrder } from './useSidebarOrder';

function normalizedDraftTitle(title?: string | null) {
  const normalized = title?.trim() ?? '';
  return normalized === 'Untitled' ? '' : normalized;
}

function branchFromIdeas(ideas: DocumentListItem[], branchId: string) {
  for (const idea of ideas) {
    const branch = idea.branches.find((entry) => entry.id === branchId);
    if (branch) return { idea, branch };
  }
  return null;
}

export function OusiaApp() {
  const { t } = useTranslation();
  const [isLoadingDocs, setIsLoadingDocs] = useState(true);
  const [documentLoadError, setDocumentLoadError] = useState<string | null>(null);
  const [sidebarHidden, setSidebarHidden] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTarget, setSettingsTarget] = useState<AnalysisSettingsTarget | null>(null);
  const [createDocumentDialogOpen, setCreateDocumentDialogOpen] = useState(false);
  const [createDocumentMode, setCreateDocumentMode] = useState<'write' | 'import'>('write');
  const [documentCreationBusy, setDocumentCreationBusy] = useState(false);
  const [documentCreationError, setDocumentCreationError] = useState<string | null>(null);
  const [branchPendingSourceId, setBranchPendingSourceId] = useState<string | null>(null);
  const [branchCreationBusy, setBranchCreationBusy] = useState(false);
  const [branchCreationError, setBranchCreationError] = useState<string | null>(null);
  const [documentPendingDeletion, setDocumentPendingDeletion] = useState<DocumentListItem | null>(null);
  const [branchPendingDeletion, setBranchPendingDeletion] = useState<DocumentBranchListItem | null>(null);
  const [documentDeletionBusy, setDocumentDeletionBusy] = useState(false);
  const [documentDeletionError, setDocumentDeletionError] = useState<string | null>(null);
  const [documentPendingExportId, setDocumentPendingExportId] = useState<string | null>(null);
  const [documentExportBusy, setDocumentExportBusy] = useState(false);
  const [documentExportError, setDocumentExportError] = useState<string | null>(null);
  const hasInitializedDocsRef = useRef(false);

  const {
    currentDocumentId,
    documentList,
    setCurrentDocument,
    setDocumentList,
    flushPendingSave,
  } = useDocumentStore();
  const receiveAnalysisProgress = useAnalysisStore((state) => state.receiveProgress);

  const {
    clearActivePanelState,
    resetDocumentPanelState,
    restorePanelUiState,
  } = useWorkspaceStore();

  const refreshDocuments = useCallback(async () => {
    const docs = (await documentService.listDocuments()).map((document) => ({
      ...document,
      title: normalizedDraftTitle(document.title),
      branches: document.branches.map((branch) => ({
        ...branch,
        title: normalizedDraftTitle(branch.title),
      })),
    }));
    setDocumentList(docs);
    return docs;
  }, [setDocumentList]);

  const sidebarOrder = useSidebarOrder(refreshDocuments);

  const openDocument = useCallback(async (
    id: string,
    options?: { title?: string; skipFlush?: boolean },
  ) => {
    if (useDocumentStore.getState().mutatingDocumentId) return;
    if (!id || id === useDocumentStore.getState().currentDocumentId) {
      return;
    }

    if (!options?.skipFlush) {
      await flushPendingSave();
    }

    const documents = useDocumentStore.getState().documentList;
    const selected = branchFromIdeas(documents, id);
    await documentService.selectBranch(id);
    setDocumentList(useDocumentStore.getState().documentList.map((idea) => (
      idea.id === selected?.idea.id ? { ...idea, activeBranchId: id } : idea
    )));
    useSettingsStore.getState().selectWorkingMode(selected?.branch.workingMode ?? 'feedback');
    setCurrentDocument(id, normalizedDraftTitle(options?.title ?? selected?.idea.title));
    restorePanelUiState(id);
  }, [
    flushPendingSave,
    restorePanelUiState,
    setCurrentDocument,
    setDocumentList,
  ]);

  const initializeDocuments = useCallback(async () => {
    setIsLoadingDocs(true);
    setDocumentLoadError(null);

    try {
      const docs = await refreshDocuments();

      if (docs.length > 0) {
        const activeBranch = docs[0].branches.find((branch) => branch.id === docs[0].activeBranchId);
        await openDocument(docs[0].activeBranchId, {
          title: docs[0].title ?? activeBranch?.title,
          skipFlush: true,
        });
      } else {
        setCurrentDocument(null);
        clearActivePanelState();
      }

      setIsLoadingDocs(false);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      console.error('Failed to load documents:', err);
      setDocumentLoadError(t('errors.loadDrafts', { message }));
      setIsLoadingDocs(false);
    }
  }, [clearActivePanelState, openDocument, refreshDocuments, setCurrentDocument, t]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void analysisService.listenToProgress(receiveAnalysisProgress)
      .then((stopListening) => {
        if (disposed) {
          stopListening();
        } else {
          unlisten = stopListening;
        }
      })
      .catch((error) => {
        console.error('Failed to listen for analysis progress:', error);
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [receiveAnalysisProgress]);

  useEffect(() => {
    if (hasInitializedDocsRef.current) {
      return;
    }
    hasInitializedDocsRef.current = true;
    void initializeDocuments();
  }, [initializeDocuments]);

  const createAndOpenDocument = useCallback(async (title: string) => {
    await flushPendingSave();
    const id = uuidv4();
    await documentService.createDocument(id, title);
    await refreshDocuments();
    useSettingsStore.getState().selectWorkingMode('feedback');
    setCurrentDocument(id, title);
    resetDocumentPanelState(id);
  }, [flushPendingSave, refreshDocuments, resetDocumentPanelState, setCurrentDocument]);

  const handleNewDocument = useCallback(() => {
    setDocumentCreationError(null);
    setCreateDocumentMode('write');
    setCreateDocumentDialogOpen(true);
  }, []);

  const handleNewArticle = useCallback(() => {
    setDocumentCreationError(null);
    setCreateDocumentMode('import');
    setCreateDocumentDialogOpen(true);
  }, []);

  useEffect(() => {
    let disposed = false;
    let stop: (() => void) | undefined;
    void listen<string>('article-imported', ({ payload: id }) => {
      void (async () => {
        try {
          await refreshDocuments();
          if (!disposed) await openDocument(id);
        } catch { toast(t('import.openFailed')); }
      })();
    }).then(unlisten => { if (disposed) unlisten(); else stop = unlisten; }).catch(() => {});
    return () => { disposed = true; stop?.(); };
  }, [openDocument, refreshDocuments, t]);

  const handleImport = async (url: string) => {
    if (documentCreationBusy) return;
    setDocumentCreationBusy(true); setDocumentCreationError(null);
    try {
      await invoke('article_open', { url, language: currentUiLocale() });
      setCreateDocumentDialogOpen(false);
    } catch (error) {
      const key = String(error);
      setDocumentCreationError(t(key in importCatalogs.en ? key as keyof typeof importCatalogs.en : 'import.failed'));
    } finally { setDocumentCreationBusy(false); }
  };

  const handleCreateDialogOpenChange = useCallback((open: boolean) => {
    if (documentCreationBusy) return;
    setCreateDocumentDialogOpen(open);
    if (!open) setDocumentCreationError(null);
  }, [documentCreationBusy]);

  const handleConfirmDocumentCreation = useCallback(async (title: string) => {
    if (documentCreationBusy) return;
    setDocumentCreationBusy(true);
    setDocumentCreationError(null);
    try {
      await createAndOpenDocument(title);
      setCreateDocumentDialogOpen(false);
    } catch (err) {
      console.error('Failed to create document:', err);
      const message = err instanceof Error ? err.message : String(err);
      setDocumentCreationError(t('errors.createDocument', { message }));
    } finally {
      setDocumentCreationBusy(false);
    }
  }, [createAndOpenDocument, documentCreationBusy, t]);

  const handleSelectDocument = useCallback(async (id: string) => {
    try {
      await openDocument(id);
    } catch (err) {
      console.error('Failed to open document:', err);
    }
  }, [openDocument]);

  const handleRequestBranchCreation = useCallback((sourceDocumentId: string) => {
    if (branchCreationBusy || useDocumentStore.getState().mutatingDocumentId) return;
    const selected = branchFromIdeas(useDocumentStore.getState().documentList, sourceDocumentId);
    if (!selected || !canCreateBranch(selected.idea.branches, sourceDocumentId)) return;
    setBranchCreationError(null);
    setBranchPendingSourceId(sourceDocumentId);
  }, [branchCreationBusy]);

  const handleBranchDialogOpenChange = useCallback((open: boolean) => {
    if (branchCreationBusy || open) return;
    setBranchCreationError(null);
    setBranchPendingSourceId(null);
  }, [branchCreationBusy]);

  const handleCreateBranch = useCallback(async (label: string) => {
    const sourceDocumentId = branchPendingSourceId;
    if (!sourceDocumentId || branchCreationBusy || useDocumentStore.getState().mutatingDocumentId) return;
    const selectedSource = branchFromIdeas(useDocumentStore.getState().documentList, sourceDocumentId);
    if (!selectedSource || !canCreateBranch(selectedSource.idea.branches, sourceDocumentId)) return;
    setBranchCreationBusy(true);
    setBranchCreationError(null);
    try {
      await flushPendingSave();
      const result = await documentService.createBranch(sourceDocumentId, label);
      const docs = await refreshDocuments();
      const selected = branchFromIdeas(docs, result.branchId);
      await openDocument(result.branchId, {
        title: selected?.idea.title,
        skipFlush: true,
      });
      resetDocumentPanelState(result.branchId);
      setBranchPendingSourceId(null);
    } catch (error) {
      console.error('Failed to create branch:', error);
      const message = error instanceof Error ? error.message : String(error);
      setBranchCreationError(t('errors.createBranch', { message }));
    } finally {
      setBranchCreationBusy(false);
    }
  }, [
    branchCreationBusy,
    branchPendingSourceId,
    flushPendingSave,
    openDocument,
    refreshDocuments,
    resetDocumentPanelState,
    t,
  ]);

  const flushDocumentBeforeExport = useCallback(async (documentId: string) => {
    if (documentId === useDocumentStore.getState().currentDocumentId) {
      await flushPendingSave();
    }
  }, [flushPendingSave]);

  const handleRequestDocumentExport = useCallback((documentId: string) => {
    if (documentExportBusy) return;
    setDocumentExportError(null);
    setDocumentPendingExportId(documentId);
  }, [documentExportBusy]);

  const handleExportDialogOpenChange = useCallback((open: boolean) => {
    if (!open && !documentExportBusy) {
      setDocumentPendingExportId(null);
    }
  }, [documentExportBusy]);

  const handleExportDocument = useCallback(async (format: ExportFormat) => {
    if (!documentPendingExportId || documentExportBusy) return;
    const documentId = documentPendingExportId;
    setDocumentPendingExportId(null);
    setDocumentExportError(null);
    setDocumentExportBusy(true);
    try {
      await flushDocumentBeforeExport(documentId);
      await documentService.exportDocument(documentId, format);
    } catch (error) {
      console.error('Failed to export document:', error);
      const message = error instanceof Error ? error.message : String(error);
      setDocumentExportError(t('errors.exportDocument', { message }));
    } finally {
      setDocumentExportBusy(false);
    }
  }, [documentExportBusy, documentPendingExportId, flushDocumentBeforeExport, t]);

  const handleCopyDocumentAsMarkdown = useCallback(async (documentId: string) => {
    if (documentExportBusy) return;
    setDocumentPendingExportId(null);
    setDocumentExportError(null);
    setDocumentExportBusy(true);
    try {
      await flushDocumentBeforeExport(documentId);
      await documentService.copyDocumentAsMarkdown(documentId);
      toast(t('toast.copied'));
    } catch (error) {
      console.error('Failed to copy document as Markdown:', error);
      const message = error instanceof Error ? error.message : String(error);
      setDocumentExportError(t('errors.copyDocument', { message }));
    } finally {
      setDocumentExportBusy(false);
    }
  }, [documentExportBusy, flushDocumentBeforeExport, t]);

  const handleRequestDocumentDeletion = useCallback((documentId: string) => {
    const document = useDocumentStore.getState().documentList.find((entry) => entry.id === documentId);
    if (!document) {
      return;
    }

    setDocumentDeletionError(null);
    setBranchPendingDeletion(null);
    setDocumentPendingDeletion(document);
  }, []);

  const handleRequestBranchDeletion = useCallback((branchId: string) => {
    const selected = branchFromIdeas(useDocumentStore.getState().documentList, branchId);
    if (!selected?.branch.parentId) return;
    setDocumentDeletionError(null);
    setBranchPendingDeletion(selected.branch);
    setDocumentPendingDeletion(selected.idea);
  }, []);

  const handleDeletionDialogOpenChange = useCallback((open: boolean) => {
    if (open) {
      return;
    }

    setDocumentDeletionError(null);
    setDocumentPendingDeletion(null);
    setBranchPendingDeletion(null);
  }, []);

  const handleConfirmDocumentDeletion = useCallback(async () => {
    if (!documentPendingDeletion || documentDeletionBusy || useDocumentStore.getState().mutatingDocumentId) {
      return;
    }

    const documentId = documentPendingDeletion.id;
    const { currentDocumentId: activeDocumentId, documentList: documents } = useDocumentStore.getState();
    const originalIndex = documents.findIndex((document) => document.id === documentId);
    if (originalIndex < 0) {
      setDocumentPendingDeletion(null);
      return;
    }

    let deletedBranchIds = branchPendingDeletion
      ? branchSubtreeIds(documents[originalIndex].branches, branchPendingDeletion.id)
      : documents[originalIndex].branches.map((branch) => branch.id);
    const wasActive = activeDocumentId !== null && deletedBranchIds.includes(activeDocumentId);
    setDocumentDeletionBusy(true);
    setDocumentDeletionError(null);

    if (wasActive) {
      try {
        await flushPendingSave();
      } catch (error) {
        console.error('Failed to save document before deletion:', error);
        setDocumentDeletionError(t('errors.saveBeforeDelete'));
        setDocumentDeletionBusy(false);
        return;
      }
    }

    let branchResult: BranchDeletionResult | undefined;
    useDocumentStore.getState().setMutation(activeDocumentId ?? documentId);
    try {
      await Promise.all(deletedBranchIds.flatMap((id) => [
        useGuidedStore.getState().cancel(id),
        useAnalysisStore.getState().cancelConversation(id),
        useAnalysisStore.getState().cancelAnalysis(id),
      ]));
      if (branchPendingDeletion) {
        branchResult = await documentService.deleteBranch(branchPendingDeletion.id);
        deletedBranchIds = branchResult.deletedBranchIds;
      } else {
        await documentService.deleteDocument(documentId);
      }
      deletedBranchIds.forEach((id) => {
        useGuidedStore.getState().forget(id);
        useAnalysisStore.getState().forget(id);
        useWorkspaceStore.getState().forget(id);
      });
    } catch (error) {
      console.error('Failed to delete document:', error);
      const message = error instanceof Error ? error.message : String(error);
      setDocumentDeletionError(t(branchPendingDeletion ? 'errors.deleteBranch' : 'errors.deleteDocument', { message }));
      useDocumentStore.getState().setMutation(null);
      setDocumentDeletionBusy(false);
      return;
    }

    useDocumentStore.getState().setMutation(null);
    const removedBranch = branchResult;
    const remainingDocuments = removedBranch ? documents.map((idea) => idea.id === removedBranch.ideaId
      ? { ...idea, activeBranchId: removedBranch.activeBranchId,
        branches: idea.branches.filter(branch => !deletedBranchIds.includes(branch.id)) }
      : idea) : documents.filter((document) => document.id !== documentId);
    setDocumentList(remainingDocuments);

    if (wasActive) {
      const replacement = remainingDocuments[originalIndex]
        ?? remainingDocuments[originalIndex - 1]
        ?? null;

      try {
        setCurrentDocument(null);
        clearActivePanelState();
        if (replacement) {
          const branch = replacement.branches.find((entry) => entry.id === replacement.activeBranchId);
          await openDocument(replacement.activeBranchId, {
            title: replacement.title ?? branch?.title,
            skipFlush: true,
          });
        } else {
          setCurrentDocument(null);
          clearActivePanelState();
        }
      } catch (error) {
        console.error('Failed to open a document after deletion:', error);
        setDocumentLoadError(t('errors.openAfterDelete'));
      }
    }

    setDocumentDeletionBusy(false);
    setDocumentDeletionError(null);
    setDocumentPendingDeletion(null);
    setBranchPendingDeletion(null);
  }, [
    clearActivePanelState,
    documentDeletionBusy,
    documentPendingDeletion,
    branchPendingDeletion,
    flushPendingSave,
    openDocument,
    setCurrentDocument,
    setDocumentList,
    t,
  ]);

  const handleShowSidebar = useCallback(() => {
    setSidebarHidden(false);
  }, []);

  const handleOpenSettings = useCallback((target: AnalysisSettingsTarget | null = null) => {
    setSettingsTarget(target);
    setSettingsOpen(true);
  }, []);

  const handleSettingsOpenChange = useCallback((open: boolean) => {
    setSettingsOpen(open);
    if (!open) {
      setSettingsTarget(null);
    }
  }, []);

  return (
    <Layout>
      <div className="relative min-w-0 flex-1 overflow-hidden">
        <AppShell
          sidebarHidden={sidebarHidden}
          onShowSidebar={handleShowSidebar}
          onNewDocument={handleNewDocument}
          onOpenSettings={() => handleOpenSettings()}
          sidebar={(
            <DraftSidebar
              documents={documentList}
              onReorder={sidebarOrder.save}
              onRefresh={refreshDocuments}
              orderingBusy={sidebarOrder.busy || documentCreationBusy || createDocumentDialogOpen
                || !!branchPendingSourceId || !!documentPendingDeletion || settingsOpen}
              currentDocumentId={currentDocumentId}
              onSelectDocument={handleSelectDocument}
              onCreateBranch={handleRequestBranchCreation}
              onExportDocument={handleRequestDocumentExport}
              onCopyDocument={(documentId) => {
                void handleCopyDocumentAsMarkdown(documentId);
              }}
              onDeleteDocument={handleRequestDocumentDeletion}
              onDeleteBranch={handleRequestBranchDeletion}
              onNewDocument={handleNewDocument}
              onOpenSettings={() => handleOpenSettings()}
              onHideSidebar={() => setSidebarHidden(true)}
              isLoading={isLoadingDocs}
              error={documentLoadError}
              documentActionBusy={sidebarOrder.busy || documentExportBusy || branchCreationBusy || documentDeletionBusy}
              onRetry={() => { void initializeDocuments(); }}
            />
          )}
          content={(
            currentDocumentId ? <DocumentWorkspace key={currentDocumentId}
              documentId={currentDocumentId} onRequireSettings={handleOpenSettings}
              onNewDocument={handleNewDocument} onOpenSettings={() => handleOpenSettings()}
              onNewBranch={handleRequestBranchCreation} />
              : <Editor showFeedbackMarkers={false} onNewDocument={handleNewDocument}
                onImportArticle={handleNewArticle} />
          )}
        />
        <CreateDocumentDialog
          open={createDocumentDialogOpen}
          initialMode={createDocumentMode}
          creating={documentCreationBusy}
          error={documentCreationError}
          onOpenChange={handleCreateDialogOpenChange}
          onConfirm={(title) => { void handleConfirmDocumentCreation(title); }}
          onImport={(url) => { void handleImport(url); }}
        />
        <CreateBranchDialog
          open={Boolean(branchPendingSourceId)}
          creating={branchCreationBusy}
          error={branchCreationError}
          onOpenChange={handleBranchDialogOpenChange}
          onConfirm={(label) => { void handleCreateBranch(label); }}
        />
        <SettingsDialog
          open={settingsOpen}
          attentionTarget={settingsTarget}
          onOpenChange={handleSettingsOpenChange}
        />
        <DeleteDocumentDialog
          document={documentPendingDeletion}
          branch={branchPendingDeletion}
          branchDescendants={branchPendingDeletion && documentPendingDeletion
            ? branchSubtreeIds(documentPendingDeletion.branches, branchPendingDeletion.id).length - 1 : 0}
          open={Boolean(documentPendingDeletion)}
          deleting={documentDeletionBusy}
          error={documentDeletionError}
          onOpenChange={handleDeletionDialogOpenChange}
          onConfirm={() => { void handleConfirmDocumentDeletion(); }}
        />
        <ExportDocumentDialog
          open={Boolean(documentPendingExportId)}
          onOpenChange={handleExportDialogOpenChange}
          onSelect={(format) => {
            void handleExportDocument(format);
          }}
        />
        <ExportErrorDialog
          error={documentExportError}
          onOpenChange={(open) => {
            if (!open) setDocumentExportError(null);
          }}
        />
        <Toaster />
      </div>
    </Layout>
  );
}
