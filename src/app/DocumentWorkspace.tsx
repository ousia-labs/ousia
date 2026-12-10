import { useEffect } from 'react';
import { LoaderCircle, RefreshCw } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { toast } from 'sonner';
import { useAnalysisPanelState } from '../analysis/useAnalysisPanelState';
import { DraftViewport } from '../draft/DraftViewport';
import { Editor } from '../draft/Editor';
import type { AnalysisSettingsTarget } from '../settings/analysisPrerequisite';
import { useAnalysisStore } from '../stores/analysisStore';
import { useDocumentStore } from '../stores/documentStore';
import { useSettingsStore } from '../stores/settingsStore';
import { useWorkspaceStore } from '../stores/workspaceStore';
import { AnalysisCommand } from './AnalysisCommand';
import { GradientRingButton } from './GradientRingButton';
import { WorkspacePanel } from './WorkspacePanel';
import { openDocumentAction } from './workspaceNavigation';
import type { DocumentAction } from '../draft/documentLinks';

export function DocumentWorkspace({ documentId, onRequireSettings, onNewDocument, onOpenSettings, onNewBranch }: {
  documentId: string;
  onRequireSettings: (target: AnalysisSettingsTarget) => void;
  onNewDocument: () => void;
  onOpenSettings: () => void;
  onNewBranch: (documentId: string) => void;
}) {
  const { t } = useTranslation();
  const analysis = useAnalysisPanelState(documentId);
  const savedVersion = useDocumentStore((state) => state.savedDraftVersion);
  const loadSnapshot = useAnalysisStore((state) => state.loadSnapshot);
  const mode = useSettingsStore((state) => state.workingMode);
  const panelOpen = useWorkspaceStore((state) => state.panelOpen);
  const showPanel = panelOpen && Boolean(analysis.snapshot);

  const activateDocumentAction = (action: DocumentAction) => {
    void openDocumentAction(documentId, action, {
      newDocument: onNewDocument, settings: onOpenSettings, newBranch: onNewBranch,
    }).then((result) => {
      if (result === 'unavailable') toast.error(t('analysis.unavailable'));
    }).catch((error) => {
      console.error('Failed to open document link:', error);
      toast.error(t('analysis.unavailable'));
    });
  };

  useEffect(() => {
    if (!analysis.refreshing) void loadSnapshot(documentId);
  }, [documentId, loadSnapshot, savedVersion, analysis.refreshing]);

  const header = <div className="flex min-w-0 flex-col items-end px-4 py-2">
    <div className="flex min-h-11 w-full min-w-0 justify-end">
      {analysis.snapshot ? (
        <GradientRingButton spinning={analysis.refreshing}
          label={t('workspace.openAnalysis')}
          onClick={() => useWorkspaceStore.getState().openPanel(documentId)} />
      ) : analysis.loading && !analysis.refreshing ? (
        <p role="status" className="flex min-w-0 items-center gap-2 text-sm text-neutral-500">
          <LoaderCircle size={15} className="shrink-0 motion-safe:animate-spin" aria-hidden="true" />
          <span className="min-w-0 break-words">{t('analysis.checkingExisting')}</span>
        </p>
      ) : !analysis.loadError || analysis.refreshing ? (
        <AnalysisCommand documentId={documentId} onRequireSettings={onRequireSettings} />
      ) : null}
    </div>
    {!analysis.snapshot && analysis.error ? (
      <div className="mt-2 w-full max-w-lg text-sm">
        <p role="alert" className="max-h-32 overflow-y-auto whitespace-pre-wrap break-words text-red-700 [overflow-wrap:anywhere]">
          {analysis.error}
        </p>
        {!analysis.refreshing ? <button type="button" disabled={analysis.loading || analysis.checkingPrerequisite}
          className="mt-2 inline-flex items-center gap-1.5 rounded-md px-2 py-1 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-400 disabled:opacity-50"
          onClick={() => {
            if (analysis.loadError) void loadSnapshot(documentId);
            else void useAnalysisStore.getState().requestAnalysis(documentId).then((target) => {
              if (target && target !== 'confirm' && useDocumentStore.getState().currentDocumentId === documentId) {
                onRequireSettings(target);
              }
            });
          }}>
          <RefreshCw size={14} aria-hidden="true" /> {t('common.retry')}
        </button> : null}
      </div>
    ) : null}
  </div>;

  return <DraftViewport
    draft={<Editor onDocumentAction={activateDocumentAction}
      header={showPanel ? null : header}
      showFeedbackMarkers={showPanel && mode === 'feedback' && analysis.selection?.kind !== 'overview'} />}
    panelOpen={showPanel}
    panel={showPanel ? <WorkspacePanel documentId={documentId} onRequireSettings={onRequireSettings}
      onClose={() => useWorkspaceStore.getState().closePanel(documentId)} /> : null}
  />;
}
