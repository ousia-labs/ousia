import type { WorkingMode } from '../types/settings';
import type { AnalysisPerspective, AnalysisSnapshot } from '../types/analysis';
import type { DocumentAction } from '../draft/documentLinks';
import { useAnalysisStore } from '../stores/analysisStore';
import { useDocumentStore } from '../stores/documentStore';
import { useGuidedStore } from '../stores/guidedStore';
import { useSettingsStore } from '../stores/settingsStore';
import { useWorkspaceStore } from '../stores/workspaceStore';

export type WorkspaceView = WorkingMode | 'overview';
type NavigationResult = 'opened' | 'unavailable' | 'ignored';

function perspectiveFeedback(snapshot: AnalysisSnapshot, perspective: AnalysisPerspective) {
  return snapshot.feedbackItems.find(item => item.status === 'active' && (
    (item.layer === 'cause' && item.cause === perspective)
    || (item.layer === 'document' && item.documentKind === perspective)
  ));
}

export async function openDocumentAction(documentId: string, action: DocumentAction, dialogs: {
  newDocument: () => void;
  settings: () => void;
  newBranch: (documentId: string) => void;
}): Promise<NavigationResult> {
  const documents = useDocumentStore.getState();
  if (documents.currentDocumentId !== documentId || documents.mutatingDocumentId) return 'ignored';
  switch (action) {
    case 'new-document': dialogs.newDocument(); return 'opened';
    case 'settings': dialogs.settings(); return 'opened';
    case 'new-branch': dialogs.newBranch(documentId); return 'opened';
    case 'overview': case 'feedback': case 'guided': return openWorkspaceView(documentId, action);
    default: return openWorkspaceView(documentId, 'feedback', action);
  }
}

export function selectedWorkspaceView(mode: WorkingMode, overviewSelected: boolean): WorkspaceView {
  return overviewSelected ? 'overview' : mode;
}

export async function openWorkspaceView(
  documentId: string,
  view: WorkspaceView,
  perspective?: AnalysisPerspective,
): Promise<NavigationResult> {
  const documents = useDocumentStore.getState();
  if (documents.currentDocumentId !== documentId || documents.mutatingDocumentId
    || useSettingsStore.getState().changing
    || useGuidedStore.getState().byDocumentId[documentId]?.changing) return 'ignored';
  const analysis = useAnalysisStore.getState();
  const snapshot = analysis.byDocumentId[documentId]?.snapshot;
  if (!snapshot || (view === 'overview' && !snapshot.overview)) return 'unavailable';
  const feedback = perspective ? perspectiveFeedback(snapshot, perspective) : undefined;
  if (perspective && (view !== 'feedback' || !feedback)) return 'unavailable';

  if (view === 'overview') {
    analysis.selectOverview(documentId);
  } else {
    await useSettingsStore.getState().setWorkingMode(documentId, view);
    const current = useAnalysisStore.getState().byDocumentId[documentId]?.snapshot;
    if (useDocumentStore.getState().currentDocumentId !== documentId
      || useDocumentStore.getState().mutatingDocumentId || current?.id !== snapshot.id) return 'ignored';
    if (perspective) {
      if (perspectiveFeedback(current, perspective)?.id !== feedback?.id) return 'unavailable';
      analysis.selectFeedback(documentId, feedback?.id);
    } else analysis.selectFeedbackSurface(documentId);
  }
  useWorkspaceStore.getState().openPanel(documentId);
  if (view === 'guided') await useGuidedStore.getState().start(documentId, snapshot.id);
  return 'opened';
}
