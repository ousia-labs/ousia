import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { analysisProgressKey } from '../i18n/analysisProgress';
import type { AnalysisSettingsTarget } from '../settings/analysisPrerequisite';
import { useAnalysisStore } from '../stores/analysisStore';
import { useDocumentStore } from '../stores/documentStore';
import { useGuidedStore } from '../stores/guidedStore';
import { GradientRingButton } from './GradientRingButton';
import { useDelayedCancelIntent } from './PendingAgentControl';
import { ReanalyzeDocumentDialog } from './ReanalyzeDocumentDialog';

export function AnalysisCommand({ documentId, onRequireSettings }: {
  documentId: string;
  onRequireSettings: (target: AnalysisSettingsTarget) => void;
}) {
  const { t } = useTranslation();
  const [confirming, setConfirming] = useState(false);
  const state = useAnalysisStore((store) => store.byDocumentId[documentId]);
  const revisionChanging = useGuidedStore((store) => store.byDocumentId[documentId]?.changing ?? false);
  const refreshing = state?.refreshing ?? false;
  const cancelling = state?.cancelling ?? false;
  const checking = state?.checkingPrerequisite ?? false;
  const idleLabel = t(state?.snapshot ? 'workspace.analyzeAgain' : 'workspace.analyze');
  const label = refreshing ? t('workspace.analyzing') : idleLabel;
  const progressLabel = cancelling ? t('workspace.cancelling')
    : state?.progress ? t(analysisProgressKey(state.progress)) : label;
  const canCancel = refreshing && !cancelling;
  const cancelIntent = useDelayedCancelIntent(canCancel);

  const analyze = async () => {
    const result = await useAnalysisStore.getState().requestAnalysis(documentId);
    if (useDocumentStore.getState().currentDocumentId !== documentId) return;
    if (result === 'confirm') setConfirming(true);
    else if (result) onRequireSettings(result);
  };

  const accessibleLabel = refreshing ? cancelling ? progressLabel : t('workspace.cancelAnalysis') : label;
  const buttonProps = {
    onClick: refreshing
      ? () => { void useAnalysisStore.getState().cancelAnalysis(documentId); }
      : () => { void analyze(); },
    disabled: cancelling || checking || revisionChanging || (!refreshing && (!state || state.loading || (!state.snapshot && Boolean(state.loadError)))),
    'aria-busy': checking,
    'aria-label': accessibleLabel,
    'data-running': refreshing,
    'data-can-cancel': canCancel,
    'data-cancel-visible': cancelIntent.visible,
    onMouseEnter: cancelIntent.onMouseEnter,
    onMouseLeave: cancelIntent.onMouseLeave,
  };
  const content = (
    <span className="block min-w-0 text-sm font-medium" aria-hidden="true">
      {refreshing ? (
        <>
          <span className="analysis-progress-label">{progressLabel}</span>
          <span className="analysis-cancel-label">{t('workspace.cancelAnalysis')}</span>
        </>
      ) : idleLabel}
    </span>
  );

  return <>
    <GradientRingButton {...buttonProps} label={label} spinning={refreshing} morphOnHover={canCancel}
      className="analysis-command">
      {content}
    </GradientRingButton>
    <span className="sr-only" role="status">{refreshing ? progressLabel : ''}</span>
    {!refreshing ? <ReanalyzeDocumentDialog open={confirming} onOpenChange={setConfirming}
      onConfirm={() => {
        setConfirming(false);
        if (useDocumentStore.getState().currentDocumentId === documentId) {
          void useAnalysisStore.getState().refreshSnapshot(documentId);
        }
      }} /> : null}
  </>;
}
