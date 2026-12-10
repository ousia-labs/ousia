import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';

const bundle = await build({
  stdin: { contents: `
    export { useAnalysisStore, emptyAnalysisDocumentState } from './src/stores/analysisStore';
    export { useWorkspaceStore } from './src/stores/workspaceStore';
    export { useDocumentStore } from './src/stores/documentStore';
    export { useSettingsStore } from './src/stores/settingsStore';
    export { useGuidedStore } from './src/stores/guidedStore';
    export { analysisService } from './src/services/analysisService';
    export { settingsService } from './src/services/settingsService';
  `, resolveDir: process.cwd() },
  bundle: true, write: false, platform: 'node', format: 'esm',
  plugins: [{ name: 'native-boundary', setup(builder) {
    builder.onResolve({ filter: /services\/(analysisService|settingsService)$/ }, ({ path }) => ({
      path: path.split('/').at(-1), namespace: 'fixture',
    }));
    builder.onLoad({ filter: /.*/, namespace: 'fixture' }, ({ path }) => ({ contents: `export const ${path} = {};` }));
  } }],
});
const { useAnalysisStore: analysis, emptyAnalysisDocumentState: empty,
  useWorkspaceStore: workspace, useDocumentStore: documents, useSettingsStore: settings,
  useGuidedStore: guided, analysisService: service, settingsService: providers } =
  await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString('base64')}`);
const tick = () => new Promise(setImmediate);
const snapshot = (id = 'complete', overview = 'Overview') => ({
  id, documentId: 'draft', overview, isCurrent: true, feedbackItems: [],
});
const deferred = () => {
  let resolve;
  const promise = new Promise((done) => { resolve = done; });
  return { promise, resolve };
};

test('deleting a branch clears its state and ignores late loads and progress', async () => {
  const id = 'deleted-branch';
  const pending = deferred();
  analysis.setState({ byDocumentId: { [id]: { ...empty(), loading: false } } });
  workspace.getState().openPanel(id);
  service.loadConversation = async () => {
    await pending.promise;
    throw new Error('Branch no longer exists');
  };
  const load = analysis.getState().loadConversation(id, 'saved', { kind: 'perspective', perspective: 'coherence' });
  analysis.getState().forget(id);
  workspace.getState().forget(id);
  pending.resolve();
  await load;
  analysis.getState().receiveProgress({ documentId: id, runId: 'old-run' });
  assert.equal(analysis.getState().byDocumentId[id], undefined);
  assert.equal(workspace.getState().panelUiStateById[id], undefined);
});

function reset(saved = null) {
  documents.setState({ currentDocumentId: 'draft', flushPendingSave: async () => {} });
  settings.setState({ workingMode: 'feedback', changing: false });
  guided.setState({ byDocumentId: {}, cancel: async () => {}, start: async () => {} });
  workspace.setState({ panelOpen: false, panelUiStateById: {} });
  analysis.setState({ byDocumentId: { draft: { ...empty(), snapshot: saved, loading: false } } });
  providers.getInferenceState = async () => ({ readiness: 'ready' });
  service.loadSnapshot = async () => saved;
  service.cancelAnalysis = async () => true;
  service.refreshSnapshot = async () => snapshot();
}

test('loading and failed snapshot reads cannot start a first analysis; retry restores saved state', async () => {
  reset();
  analysis.setState({ byDocumentId: {} });
  let calls = 0;
  providers.getInferenceState = async () => { calls += 1; throw new Error('Should not run'); };
  assert.equal(await analysis.getState().requestAnalysis('draft'), null);
  const load = deferred();
  service.loadSnapshot = () => load.promise;
  const pending = analysis.getState().loadSnapshot('draft');
  assert.equal(analysis.getState().byDocumentId.draft.loading, true);
  await analysis.getState().requestAnalysis('draft');
  load.resolve(null);
  await pending;
  assert.equal(analysis.getState().byDocumentId.draft.loading, false);
  service.loadSnapshot = async () => { throw new Error('Read failed'); };
  await analysis.getState().loadSnapshot('draft');
  assert.equal(analysis.getState().byDocumentId.draft.loadError, 'Read failed');
  await analysis.getState().requestAnalysis('draft');
  assert.equal(calls, 0);
  service.loadSnapshot = async () => snapshot('saved');
  await analysis.getState().loadSnapshot('draft');
  assert.equal(analysis.getState().byDocumentId.draft.loadError, null);
  assert.equal(analysis.getState().byDocumentId.draft.snapshot.id, 'saved');
  assert.equal(workspace.getState().panelOpen, false);
});

test('account prerequisites route to settings without starting or opening a panel', async () => {
  for (const [provider, target] of [
    [{ readiness: 'signed_out' }, 'openai_account'],
    [{ readiness: 'signing_in' }, 'openai_account'],
    [{ readiness: 'error' }, 'openai_account'],
  ]) {
    reset();
    let calls = 0;
    service.refreshSnapshot = async () => { calls += 1; return snapshot(); };
    providers.getInferenceState = async () => provider;
    assert.equal(await analysis.getState().requestAnalysis('draft'), target);
    assert.equal(calls, 0);
    assert.equal(workspace.getState().panelOpen, false);
    assert.equal(analysis.getState().byDocumentId.draft.checkingPrerequisite, false);
  }
});

test('duplicate clicks share prerequisite checking and the first run opens only on success', async () => {
  reset();
  const setup = deferred();
  const run = deferred();
  let checks = 0;
  let runs = 0;
  providers.getInferenceState = () => { checks += 1; return setup.promise; };
  service.refreshSnapshot = () => { runs += 1; return run.promise; };
  const request = analysis.getState().requestAnalysis('draft');
  assert.equal(analysis.getState().byDocumentId.draft.checkingPrerequisite, true);
  await analysis.getState().requestAnalysis('draft');
  setup.resolve({ readiness: 'ready' });
  await request;
  await tick();
  await analysis.getState().requestAnalysis('draft');
  assert.equal(checks, 1);
  assert.equal(runs, 1);
  assert.equal(workspace.getState().panelOpen, false);
  const runId = analysis.getState().byDocumentId.draft.activeRunId;
  analysis.getState().receiveProgress({ documentId: 'draft', runId, stage: 'mapping_argument', state: 'running' });
  assert.equal(analysis.getState().byDocumentId.draft.progress.stage, 'mapping_argument');
  run.resolve(snapshot());
  await tick();
  assert.equal(workspace.getState().panelOpen, true);
  assert.deepEqual(analysis.getState().byDocumentId.draft.selection, { kind: 'overview' });
});

test('a first completion without overview still opens the panel', async () => {
  reset();
  service.refreshSnapshot = async () => snapshot('legacy', null);
  await analysis.getState().refreshSnapshot('draft');
  assert.equal(workspace.getState().panelOpen, true);
});

test('first-run failure survives draft reload and can be retried', async () => {
  reset();
  service.refreshSnapshot = async () => { throw new Error('Analysis failed'); };
  await analysis.getState().refreshSnapshot('draft');
  await analysis.getState().loadSnapshot('draft');
  assert.equal(analysis.getState().byDocumentId.draft.error, 'Analysis failed');
  assert.equal(analysis.getState().byDocumentId.draft.snapshot, null);
  assert.equal(workspace.getState().panelOpen, false);
  service.refreshSnapshot = async () => snapshot();
  await analysis.getState().requestAnalysis('draft');
  await tick();
  assert.equal(analysis.getState().byDocumentId.draft.error, null);
  assert.equal(workspace.getState().panelOpen, true);
});

test('cancellation waits for acknowledgement; cancellation failures leave the run active', async () => {
  reset();
  const run = deferred();
  service.refreshSnapshot = () => run.promise;
  const pending = analysis.getState().refreshSnapshot('draft');
  await tick();
  service.cancelAnalysis = async () => { throw new Error('Could not cancel'); };
  await analysis.getState().cancelAnalysis('draft');
  assert.equal(analysis.getState().byDocumentId.draft.refreshing, true);
  assert.equal(analysis.getState().byDocumentId.draft.cancelling, false);
  assert.equal(analysis.getState().byDocumentId.draft.error, 'Could not cancel');
  service.cancelAnalysis = async () => true;
  await analysis.getState().cancelAnalysis('draft');
  assert.equal(analysis.getState().byDocumentId.draft.cancelling, true);
  assert.equal(analysis.getState().byDocumentId.draft.refreshing, true);
  run.resolve(null);
  await pending;
  assert.equal(analysis.getState().byDocumentId.draft.refreshing, false);
  assert.equal(analysis.getState().byDocumentId.draft.error, null);
  assert.equal(workspace.getState().panelOpen, false);
});

test('navigation during prerequisites does not start an old-document run or open settings', async () => {
  reset();
  const setup = deferred();
  providers.getInferenceState = () => setup.promise;
  let runs = 0;
  service.refreshSnapshot = async () => { runs += 1; return snapshot(); };
  const pending = analysis.getState().requestAnalysis('draft');
  documents.setState({ currentDocumentId: 'other' });
  setup.resolve({ readiness: 'signed_out' });
  assert.equal(await pending, null);
  assert.equal(runs, 0);
  assert.equal(workspace.getState().panelOpen, false);
});

test('background completion stays in its document and cannot adopt another document mode', async () => {
  reset();
  const run = deferred();
  service.refreshSnapshot = () => run.promise;
  let guidedStarts = 0;
  guided.setState({ start: async () => { guidedStarts += 1; } });
  const pending = analysis.getState().refreshSnapshot('draft');
  await tick();
  documents.setState({ currentDocumentId: 'other' });
  settings.setState({ workingMode: 'guided' });
  run.resolve(snapshot());
  await pending;
  assert.equal(guidedStarts, 0);
  assert.equal(workspace.getState().panelOpen, false);
  assert.equal(documents.getState().currentDocumentId, 'other');
  assert.equal(analysis.getState().byDocumentId.draft.snapshot.id, 'complete');
});

test('Guided completion is prepared without a mounted panel', async () => {
  reset();
  settings.setState({ workingMode: 'guided' });
  const prepared = [];
  guided.setState({ start: async (...args) => { prepared.push(args); } });
  await analysis.getState().refreshSnapshot('draft');
  assert.deepEqual(prepared, [['draft', 'complete']]);
  assert.equal(workspace.getState().panelOpen, true);
  assert.equal(settings.getState().workingMode, 'guided');
});

test('saved snapshots reopen without inference, and unchanged reanalysis still asks for confirmation', async () => {
  reset(snapshot());
  let runs = 0;
  service.refreshSnapshot = async () => { runs += 1; return snapshot('next'); };
  await analysis.getState().loadSnapshot('draft');
  workspace.getState().openPanel('draft');
  assert.equal(runs, 0);
  assert.equal(await analysis.getState().requestAnalysis('draft'), 'confirm');
  assert.equal(runs, 0);
  await analysis.getState().refreshSnapshot('draft');
  assert.equal(runs, 1);
  assert.equal(analysis.getState().byDocumentId.draft.snapshot.id, 'next');
});

test('a load started before analysis cannot replace the completed result', async () => {
  reset();
  const load = deferred();
  service.loadSnapshot = () => load.promise;
  const reading = analysis.getState().loadSnapshot('draft');
  await analysis.getState().refreshSnapshot('draft');
  load.resolve(null);
  await reading;
  assert.equal(analysis.getState().byDocumentId.draft.snapshot.id, 'complete');
  assert.equal(analysis.getState().byDocumentId.draft.loading, false);
});

test('a background snapshot read is scoped to its source and cannot restore a deleted document', async () => {
  for (const deleted of [false, true]) {
    reset();
    const load = deferred();
    service.loadSnapshot = () => load.promise;
    const reading = analysis.getState().loadSnapshot('draft');
    documents.setState({ currentDocumentId: 'other' });
    if (deleted) analysis.setState({ byDocumentId: {} });
    load.resolve(snapshot('saved'));
    await reading;
    assert.equal(analysis.getState().byDocumentId.draft?.snapshot?.id, deleted ? undefined : 'saved');
    assert.equal(workspace.getState().panelOpen, false);
  }
});

test('reanalysis retains the previous snapshot throughout its run', async () => {
  const previous = { ...snapshot('previous'), isCurrent: false };
  reset(previous);
  workspace.getState().openPanel('draft');
  const run = deferred();
  service.refreshSnapshot = () => run.promise;
  await analysis.getState().requestAnalysis('draft');
  await tick();
  assert.equal(analysis.getState().byDocumentId.draft.snapshot, previous);
  assert.equal(analysis.getState().byDocumentId.draft.refreshing, true);
  assert.equal(workspace.getState().panelOpen, true);
  run.resolve(snapshot('next'));
  await tick();
  assert.equal(analysis.getState().byDocumentId.draft.snapshot.id, 'next');
});
