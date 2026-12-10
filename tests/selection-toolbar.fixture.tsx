import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Editor } from '../src/draft/Editor';
import { DraftViewport } from '../src/draft/DraftViewport';
import { useDocumentStore } from '../src/stores/documentStore';
import { useAnalysisStore } from '../src/stores/analysisStore';
import { AnalysisOverview } from '../src/analysis/AnalysisOverview';
import type { AnalysisSnapshot, ParagraphReference } from '../src/types';
import type { GuidedProposal } from '../src/types/guided';
import { useGuidedStore } from '../src/stores/guidedStore';
import { guidedService } from '../src/services/guidedService';
import { documentService } from '../src/services/documentService';
import { setUiLocale } from '../src/i18n';
import { editorHtmlToMarkdown, markdownToEditorHtml } from '../src/draft/markdown';

import '../src/index.css';
const initial = {
  a: { title: 'Formatting test', content: 'Alpha beta gamma.\n\nDelta epsilon zeta.\n\n'
    + Array.from({ length: 20 }, (_, i) => `Extra paragraph ${i + 1}.`).join('\n\n'), revision: '1' },
  b: { title: 'Another idea', content: 'An untouched document.', revision: '1' },
};
let persisted = JSON.parse(localStorage.getItem('selection-fixture') ?? JSON.stringify(initial));
const persist = () => localStorage.setItem('selection-fixture', JSON.stringify(persisted));
const testState = {
  saves: [] as { id: string; content: string; title: string; expected: string }[],
  read: (id = 'a') => structuredClone(persisted[id]),
  renderedContent: () => editorHtmlToMarkdown(document.querySelector('.tiptap')?.innerHTML ?? ''),
  roundTrip: (html: string) => {
    const markdown = editorHtmlToMarkdown(html);
    const reopened = markdownToEditorHtml(markdown);
    const document = new DOMParser().parseFromString(reopened, 'text/html');
    return { markdown, html: reopened, text: document.body.textContent,
      normalized: editorHtmlToMarkdown(reopened) };
  },
  flush: async () => {}, lock: (_locked: boolean) => {},
  switchDocument: async (_id: string) => {}, resetContent: (_content: string) => {},
  locale: setUiLocale, unmount: () => {}, setPanelOpen: (_open: boolean) => {}, setTitle: (_title: string) => {},
  installAnalysis: () => {},
  installReview: (_proposal: Partial<GuidedProposal>) => {},
  revealReference: (reference: ParagraphReference) => useDocumentStore.getState()
    .revealParagraphReference(useDocumentStore.getState().currentDocumentId!, reference),
  readSource: () => useDocumentStore.getState().editorBridge?.readSource(),
};
Object.assign(window, { __test: testState });
useAnalysisStore.setState({ loadSnapshot: async () => {} });
useGuidedStore.setState({ load: async () => {} });
documentService.loadRevision = async id => structuredClone(persisted[id]);
documentService.saveDraft = async (id, content, title, expected) => {
  if (persisted[id].revision !== expected) throw new Error('Fixture revision conflict.');
  testState.saves.push({ id, content, title, expected });
  const revision = String(Number(expected) + 1);
  persisted[id] = { title, content, revision };
  persist();
  return revision;
};

function Fixture() {
  const [selected, setSelected] = useState('a');
  const [panelOpen, setPanelOpen] = useState(false);
  const [analysis, setAnalysis] = useState<AnalysisSnapshot | null>(null);
  testState.installReview = changes => {
    const before = structuredClone(persisted[selected]);
    const proposal: GuidedProposal = { id: 'review', messageId: 'reply', snapshotId: 'analysis',
      before, after: { ...before, revision: 'accepted' }, edits: [], moves: [], status: 'pending', ...changes };
    const state = { document: before, canUndo: false,
      conversation: { id: 'conversation', documentId: selected, snapshotId: 'analysis',
        messages: [], proposals: [proposal], revealedMessageIds: [] } };
    useGuidedStore.getState().setInput(selected, '');
    useGuidedStore.setState(store => ({ byDocumentId: { ...store.byDocumentId,
      [selected]: { ...store.byDocumentId[selected], state, reviewId: proposal.id } } }));
    guidedService.revise = async (_id, _proposalId, action) => {
      proposal.status = action === 'keep' ? 'kept' : 'rejected';
      if (action === 'keep') {
        state.document = proposal.after;
        persisted[selected] = structuredClone(proposal.after);
        persist();
      }
      return structuredClone(state);
    };
  };
  testState.installAnalysis = () => {
    const source = persisted[selected];
    const snapshot = { id: 'analysis', documentId: selected, sourceTitle: source.title, sourceText: source.content,
      draftHash: 'source-hash', isCurrent: true, overview: 'The original analysis.', overviewRevealed: true,
      feedbackItems: [], overviewReferences: [], analysisVersion: 1, assessmentRunId: 'assessment',
      language: 'en', provenance: { provider: 'openai', model: 'mock' }, createdAt: '',
      documentAnalysis: { summary: 'Summary', coherence: '', cohesion: '', tensions: [] } } as AnalysisSnapshot;
    setAnalysis(snapshot);
    useAnalysisStore.setState({ byDocumentId: {
      [selected]: { ...useAnalysisStore.getState().byDocumentId[selected], snapshot, refreshing: true },
    } });
  };
  testState.flush = () => useDocumentStore.getState().flushPendingSave();
  testState.setPanelOpen = setPanelOpen;
  testState.setTitle = next => {
    useDocumentStore.getState().setCurrentTitle(next);
  };
  testState.lock = locked => {
    useDocumentStore.getState().setMutation(locked ? selected : null);
  };
  testState.switchDocument = async id => {
    await testState.flush();
    setSelected(id);
    useDocumentStore.getState().setCurrentDocument(id, persisted[id].title);
  };
  testState.resetContent = next => {
    persisted[selected].content = next;
    persisted[selected].revision = String(Number(persisted[selected].revision) + 1);
    persist();
    useDocumentStore.getState().bumpDraftVersion();
  };
  return <div style={{ height: 600, display: 'flex', flexDirection: 'column' }}>
    <input aria-label="Outside editor" style={{ flexShrink: 0, height: 40 }} />
    <DraftViewport panelOpen={panelOpen}
      panel={panelOpen ? <div data-fixture-panel>Mock analysis</div> : null}
      draft={<Editor showFeedbackMarkers={false} header={panelOpen ? null
        : <div data-fixture-draft-header style={{ height: 60, textAlign: 'right' }}>Mock analysis command</div>} />} />
    {analysis ? <AnalysisOverview snapshot={analysis} /> : null}
  </div>;
}
useDocumentStore.getState().setCurrentDocument('a', persisted.a.title);
const root = createRoot(document.getElementById('root')!);
testState.unmount = () => root.unmount();
await setUiLocale('en');
root.render(<Fixture />);
