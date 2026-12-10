import { Compass, Route, Summary } from 'lucide-react';
import { useRef, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { AnalysisPanel } from '../analysis';
import { EmptyAnalysis } from '../analysis/AnalysisPanel';
import { useAnalysisPanelState } from '../analysis/useAnalysisPanelState';
import type { AnalysisSettingsTarget } from '../settings/analysisPrerequisite';
import { AnalysisCommand } from './AnalysisCommand';
import { PanelCloseButton } from './PanelCloseButton';
import { useSettingsStore } from '../stores/settingsStore';
import { useGuidedStore } from '../stores/guidedStore';
import { GuidedPanel } from '../guided/GuidedPanel';
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '../components/ui/tooltip';
import { openWorkspaceView, selectedWorkspaceView, type WorkspaceView } from './workspaceNavigation';

interface WorkspacePanelProps {
  documentId: string;
  onClose: () => void;
  onRequireSettings: (target: AnalysisSettingsTarget) => void;
}

export function WorkspacePanel({
  documentId,
  onClose,
  onRequireSettings,
}: WorkspacePanelProps) {
  const { t } = useTranslation();
  const workingMode = useSettingsStore((state) => state.workingMode);
  const changingMode = useSettingsStore((state) => state.changing);
  const revisionChanging = useGuidedStore((state) => state.byDocumentId[documentId]?.changing ?? false);
  const documentState = useAnalysisPanelState(documentId);
  const overviewAvailable = Boolean(documentState?.snapshot?.overview);
  const workspaceView = selectedWorkspaceView(workingMode,
    overviewAvailable && documentState.selection?.kind === 'overview');
  const tabRefs = useRef<Partial<Record<WorkspaceView, HTMLButtonElement | null>>>({});
  const hasSnapshot = Boolean(documentState?.snapshot);
  const loading = documentState?.loading ?? true;
  const refreshing = documentState?.refreshing ?? false;
  const showAnalyze = refreshing || !loading;

  const workspaceTabs = [
    { id: 'feedback' as const, Icon: Compass, label: t('settings.modeFeedback') },
    { id: 'guided' as const, Icon: Route, label: t('settings.modeGuided') },
    ...(overviewAvailable
      ? [{ id: 'overview' as const, Icon: Summary, label: t('workspace.overview') }]
      : []),
  ];

  const activateWorkspaceTab = (view: WorkspaceView) => {
    void openWorkspaceView(documentId, view).catch((error) => {
      console.error('Failed to change workspace view:', error);
    });
  };

  const handleTabKeyDown = (
    event: KeyboardEvent<HTMLButtonElement>,
    index: number,
  ) => {
    let nextIndex: number | undefined;
    if (event.key === 'ArrowRight') nextIndex = (index + 1) % workspaceTabs.length;
    if (event.key === 'ArrowLeft') nextIndex = (index - 1 + workspaceTabs.length) % workspaceTabs.length;
    if (event.key === 'Home') nextIndex = 0;
    if (event.key === 'End') nextIndex = workspaceTabs.length - 1;
    if (nextIndex === undefined) return;
    event.preventDefault();
    const nextTab = workspaceTabs[nextIndex];
    activateWorkspaceTab(nextTab.id);
    tabRefs.current[nextTab.id]?.focus();
  };

  return (
    <>
      <div className="relative flex h-full min-h-0 min-w-0 flex-col" style={{ backgroundColor: 'var(--color-bg-primary)' }}>
        <div
          className="z-10 flex shrink-0 items-center justify-between gap-3 px-3 py-3"
          style={{ minHeight: 'var(--workspace-header-height)' }}
        >
          <div className="flex min-w-0 items-center">
            {showAnalyze ? (
              <AnalysisCommand documentId={documentId} onRequireSettings={onRequireSettings} />
            ) : <div aria-hidden="true" />}
          </div>
          <div className="flex shrink-0 items-center gap-3">
            {hasSnapshot ? <TooltipProvider delayDuration={400}>
              <div
                role="tablist"
                aria-label={t('workspace.views')}
                className="flex shrink-0 items-center gap-0.5"
              >
                {workspaceTabs.map(({ id, Icon, label }, index) => {
                  const selected = workspaceView === id;
                  return (
                    <Tooltip key={id}>
                      <TooltipTrigger asChild>
                        <button
                          ref={(node) => { tabRefs.current[id] = node; }}
                          id={`workspace-${id}-tab`}
                          type="button"
                          role="tab"
                          aria-controls="workspace-panel-content"
                          aria-label={label}
                          aria-selected={selected}
                          tabIndex={selected ? 0 : -1}
                          disabled={changingMode || revisionChanging}
                          onClick={() => activateWorkspaceTab(id)}
                          onKeyDown={(event) => handleTabKeyDown(event, index)}
                          className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-md transition-colors enabled:hover:bg-control-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-300 disabled:cursor-default disabled:opacity-45 ${
                            selected
                              ? 'bg-control-hover text-neutral-900'
                              : 'text-neutral-400 hover:text-neutral-800'
                          }`}
                        >
                          <Icon size={17} aria-hidden="true" />
                        </button>
                      </TooltipTrigger>
                      <TooltipContent side="bottom" sideOffset={6}>{label}</TooltipContent>
                    </Tooltip>
                  );
                })}
              </div>
            </TooltipProvider> : null}
            <PanelCloseButton label={t('workspace.close')} onClick={onClose} />
          </div>
        </div>
        <div
          id="workspace-panel-content"
          role={hasSnapshot ? 'tabpanel' : undefined}
          aria-labelledby={hasSnapshot ? `workspace-${workspaceView}-tab` : undefined}
          className="relative min-h-0 min-w-0 flex-1"
        >
          {!hasSnapshot ? (
            <EmptyAnalysis
              loading={loading}
              refreshing={refreshing}
              error={documentState.error}
              onRetry={() => { void documentState.loadSnapshot(); }}
            />
          ) : workspaceView === 'guided'
            ? <GuidedPanel key={documentId} documentId={documentId} />
            : <AnalysisPanel documentId={documentId} />}
        </div>
      </div>
    </>
  );
}
