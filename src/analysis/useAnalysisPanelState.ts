import { useAnalysisStore, emptyAnalysisDocumentState } from '../stores/analysisStore';

export function useAnalysisPanelState(documentId: string) {
  const storedDocumentState = useAnalysisStore((state) => state.byDocumentId[documentId]);
  const documentState = storedDocumentState ?? emptyAnalysisDocumentState();
  const loadSnapshot = useAnalysisStore((state) => state.loadSnapshot);
  const refreshSnapshot = useAnalysisStore((state) => state.refreshSnapshot);
  const setFeedbackStatus = useAnalysisStore((state) => state.setFeedbackStatus);

  return {
    ...documentState,
    error: documentState.loadError ?? documentState.error,
    loadSnapshot: () => loadSnapshot(documentId),
    refreshSnapshot: () => refreshSnapshot(documentId),
    setFeedbackStatus: (feedbackId: string, status: Parameters<typeof setFeedbackStatus>[2]) => (
      setFeedbackStatus(documentId, feedbackId, status)
    ),
    updatingFeedbackIds: new Set(documentState.updatingFeedbackIds),
  };
}
