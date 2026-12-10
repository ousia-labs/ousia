import { useCallback, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Toaster } from 'sonner';
import { DraftSidebar } from '../src/draft/DraftSidebar';
import { useSidebarOrder } from '../src/app/useSidebarOrder';
import { useDocumentStore } from '../src/stores/documentStore';
import { applySidebarOrder } from '../src/draft/sidebarOrder';
import type { DocumentListItem } from '../src/types/document';
import { setUiLocale } from '../src/i18n';
import '../src/index.css';

const branch = (id: string, parentId: string | null, number: number) => ({ id, parentId,
  branchNumber: number, label: id, title: 'Idea', workingMode: 'feedback' as const });
const initial: DocumentListItem[] = [
  { id: 'a', title: 'Alpha', draftNumber: 1, activeBranchId: 'a', branches: [branch('a', null, 0), branch('a1', 'a', 1), branch('a2', 'a', 2)] },
  { id: 'b', title: 'Beta', draftNumber: 2, activeBranchId: 'b', branches: [branch('b', null, 0), branch('b1', 'b', 1), branch('b2', 'b', 2)] },
  { id: 'c', title: 'Gamma', draftNumber: 3, activeBranchId: 'c', branches: [branch('c', null, 0)] },
];
let persisted = structuredClone(initial);
const testState = {
  saves: [] as { ids: string[]; parentId: string | null }[],
  selected: [] as string[], actions: [] as string[], refreshes: 0,
  fail: false, failRefresh: false, holdSave: false, release: () => {},
  setBusy: (_busy: boolean) => {},
  navigate: (_id: string) => {},
  unload: () => { useDocumentStore.getState().setDocumentList([]); },
  reload: async () => {},
  editTitle: () => {
    persisted[0].title = 'Edited Alpha';
    useDocumentStore.getState().upsertDocument({ id: 'a', title: 'Edited Alpha' });
  },
  removeBranch: () => {
    persisted[0].branches = persisted[0].branches.filter(branch => branch.id !== 'a2');
    useDocumentStore.getState().setDocumentList(structuredClone(persisted));
  },
  setBranchCount: (count: number) => {
    persisted[0].branches = [branch('a', null, 0), ...Array.from({ length: count }, (_, i) =>
      branch(`a${i + 1}`, 'a', i + 1))];
    useDocumentStore.getState().setDocumentList(structuredClone(persisted));
  },
  manyIdeas: () => {
    persisted = [...persisted, ...Array.from({ length: 30 }, (_, i) => ({
      id: `extra-${i}`, title: `Extra ${i}`, draftNumber: i + 4, activeBranchId: `extra-${i}`,
      branches: [branch(`extra-${i}`, null, 0)],
    }))];
    useDocumentStore.getState().setDocumentList(structuredClone(persisted));
  },
  unmount: () => {},
};
Object.assign(window, { __test: testState, isTauri: true, __TAURI_INTERNALS__: {
  async invoke(command: string, args: { payload: { ids: string[]; parentId: string | null } }) {
    if (command === 'list_documents') {
      testState.refreshes++;
      if (testState.failRefresh) throw new Error('Simulated reload failure.');
      return structuredClone(persisted);
    }
    if (command !== 'save_sidebar_order') throw new Error(`Unexpected IPC: ${command}`);
    testState.saves.push(structuredClone(args.payload));
    if (testState.holdSave) await new Promise<void>(resolve => { testState.release = resolve; });
    if (testState.fail) throw new Error('Simulated save failure.');
    persisted = applySidebarOrder(persisted, args.payload);
  },
} });
useDocumentStore.getState().setDocumentList(initial);

function Fixture() {
  const documents = useDocumentStore(state => state.documentList);
  const [selected, setSelected] = useState('a');
  const [busy, setBusy] = useState(false);
  testState.setBusy = setBusy;
  testState.navigate = setSelected;
  const refresh = useCallback(async () => {
    const fresh = await (window as any).__TAURI_INTERNALS__.invoke('list_documents');
    useDocumentStore.getState().setDocumentList(fresh);
  }, []);
  testState.reload = refresh;
  const order = useSidebarOrder(refresh);
  return <><div style={{ width: 300, height: 480 }}>
    <DraftSidebar documents={documents} currentDocumentId={selected} onReorder={order.save}
      onRefresh={refresh} orderingBusy={busy || order.busy} documentActionBusy={busy || order.busy}
      onSelectDocument={id => { testState.selected.push(id); setSelected(id); }}
      onCreateBranch={id => testState.actions.push(`create:${id}`)}
      onExportDocument={id => testState.actions.push(`export:${id}`)}
      onCopyDocument={id => testState.actions.push(`copy:${id}`)}
      onDeleteDocument={id => testState.actions.push(`delete:${id}`)}
      onDeleteBranch={id => testState.actions.push(`delete:${id}`)}
      onNewDocument={() => testState.actions.push('new')} />
  </div><Toaster /></>;
}
const root = createRoot(document.getElementById('root')!);
testState.unmount = () => root.unmount();
await setUiLocale('en');
root.render(<Fixture />);
