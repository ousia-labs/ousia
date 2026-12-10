import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';

// Exercise the real store while replacing only the native service boundary.
const bundle = await build({
  stdin: { contents: `
    export { useAnalysisStore, emptyAnalysisDocumentState } from './src/stores/analysisStore';
    export { useWorkspaceStore } from './src/stores/workspaceStore';
    export { useDocumentStore } from './src/stores/documentStore';
    export { useSettingsStore } from './src/stores/settingsStore';
    export { useConversationRunStore } from './src/stores/conversationRunStore';
    export { analysisService } from './src/services/analysisService';
  `, resolveDir: process.cwd() },
  bundle: true, write: false, platform: 'node', format: 'esm',
  plugins: [{ name: 'native-service-fixture', setup(builder) {
    builder.onResolve({ filter: /services\/analysisService$/ }, () => ({ path: 'analysis', namespace: 'fixture' }));
    builder.onLoad({ filter: /.*/, namespace: 'fixture' }, () => ({ contents: 'export const analysisService = {};' }));
  } }],
});
const { useAnalysisStore: store, emptyAnalysisDocumentState: empty, useWorkspaceStore: workspace,
  useDocumentStore: documents, useSettingsStore: settings,
  useConversationRunStore: conversationRuns, analysisService: service } =
  await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString('base64')}`);
const snapshot = (id, overview) => ({ id, documentId: 'draft', overview, feedbackItems: [{ id: `${id}:why`, layer: 'cause', cause: 'why', status: 'active', rank: 1 }] });
function reset(previous = null) {
  documents.setState({ currentDocumentId: 'draft' });
  settings.setState({ workingMode: 'feedback', changing: false });
  conversationRuns.setState({ activeByDocumentId: {} });
  store.setState({ byDocumentId: { draft: { ...empty(), snapshot: previous, loading: false } } });
  workspace.getState().closePanel('draft');
  service.loadConversation = async (documentId, snapshotId, context) => ({
    id: `conversation:${context.perspective ?? context.feedbackId}`,
    documentId,
    snapshotId,
    context,
    messages: [{ id: `opening:${snapshotId}`, role: 'assistant', text: 'Start here.', snapshotId }],
    revealedMessageIds: [],
    createdAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-01T00:00:00Z',
  });
}

const deferred = () => {
  let resolve;
  const promise = new Promise((yes) => { resolve = yes; });
  return { promise, resolve };
};

test('overview and feedback selection are exclusive and preserve chat and composer input', async () => {
  reset();
  service.refreshSnapshot = async () => snapshot('new', 'The purpose is clear.');
  await store.getState().refreshSnapshot('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
  assert.equal(workspace.getState().panelOpen, true);
  const conversation = { messages: [{ text: 'A preserved reply.' }] };
  store.setState({ byDocumentId: { draft: {
    ...store.getState().byDocumentId.draft,
    conversationByContext: { 'perspective:why': conversation },
    draftInputByContext: { 'perspective:why': 'Unsent question' },
  } } });
  store.getState().selectFeedback('draft', 'new:why');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'new:why' });
  store.getState().selectOverview('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
  store.getState().selectOverview('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
  store.getState().selectFeedback('draft', 'new:why');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'new:why' });
  assert.equal(store.getState().byDocumentId.draft.conversationByContext['perspective:why'], conversation);
  assert.equal(store.getState().byDocumentId.draft.draftInputByContext['perspective:why'], 'Unsent question');
});

test('feedback surface leaves overview and selects the first active item', () => {
  reset(snapshot('saved', 'Overview'));
  store.getState().selectOverview('draft');
  store.getState().selectFeedbackSurface('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, {
    kind: 'feedback',
    feedbackId: 'saved:why',
  });
  store.getState().selectFeedbackSurface('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, {
    kind: 'feedback',
    feedbackId: 'saved:why',
  });
});

test('first load and first completed analysis open overview and preload self-guided coherence', async () => {
  for (const operation of ['loadSnapshot', 'refreshSnapshot']) {
    reset();
    const next = {
      ...snapshot('first', 'Overview'),
      feedbackItems: [
        ...snapshot('first').feedbackItems,
        { id: 'first:coherence', layer: 'document', documentKind: 'coherence', status: 'active', rank: 10 },
      ],
    };
    service[operation] = async () => next;
    await store.getState()[operation]('draft');
    assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
    assert.ok(store.getState().byDocumentId.draft.conversationByContext['perspective:coherence']);
    workspace.getState().closePanel('draft');
    workspace.getState().openPanel('draft');
    assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
    store.getState().selectFeedbackSurface('draft');
    assert.deepEqual(store.getState().byDocumentId.draft.selection, {
      kind: 'feedback', feedbackId: 'first:coherence',
    });
  }
});

test('self-guided defaults to active coherence without replacing an existing selection', () => {
  const saved = {
    ...snapshot('saved', 'Overview'),
    feedbackItems: [
      ...snapshot('saved').feedbackItems,
      { id: 'saved:coherence', layer: 'document', documentKind: 'coherence', status: 'active', rank: 10 },
    ],
  };
  reset(saved);
  store.getState().selectOverview('draft');
  store.getState().selectFeedbackSurface('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'saved:coherence' });
  store.getState().selectFeedback('draft', 'saved:why');
  store.getState().selectFeedbackSurface('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'saved:why' });
  reset({ ...saved, feedbackItems: saved.feedbackItems.map((item) => (
    item.documentKind === 'coherence' ? { ...item, status: 'dismissed' } : item
  )) });
  store.getState().selectFeedbackSurface('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'saved:why' });
});

test('overview reveal is marked once and survives a stale same-snapshot reload', async () => {
  const current = { ...snapshot('saved', 'Overview'), overviewRevealed: false };
  reset(current);
  const reading = deferred();
  const marking = deferred();
  const calls = [];
  service.loadSnapshot = () => reading.promise;
  service.markOverviewRevealed = (documentId, snapshotId) => {
    calls.push([documentId, snapshotId]);
    return marking.promise;
  };
  const load = store.getState().loadSnapshot('draft');
  const reveal = store.getState().markOverviewRevealed('draft', 'saved');
  assert.equal(store.getState().byDocumentId.draft.snapshot.overviewRevealed, true);
  await store.getState().markOverviewRevealed('draft', 'saved');
  reading.resolve(current);
  await load;
  assert.equal(store.getState().byDocumentId.draft.snapshot.overviewRevealed, true);
  marking.resolve();
  await reveal;
  assert.deepEqual(calls, [['draft', 'saved']]);
  service.loadSnapshot = async () => ({ ...snapshot('next', 'New overview'), overviewRevealed: false });
  await store.getState().loadSnapshot('draft');
  await store.getState().markOverviewRevealed('draft', 'saved');
  assert.equal(store.getState().byDocumentId.draft.snapshot.overviewRevealed, false);
  assert.equal(calls.length, 1);
});

test('a delayed overview reveal failure cannot replace another snapshot or restore a deleted document', async () => {
  for (const deleted of [false, true]) {
    reset(snapshot('saved', 'Overview'));
    let reject;
    service.markOverviewRevealed = () => new Promise((_, fail) => { reject = fail; });
    const reveal = store.getState().markOverviewRevealed('draft', 'saved');
    if (deleted) store.setState({ byDocumentId: {} });
    else reset(snapshot('next', 'New overview'));
    reject(new Error('Write failed'));
    await reveal;
    assert.equal(store.getState().byDocumentId.draft?.snapshot?.id, deleted ? undefined : 'next');
    assert.equal(store.getState().byDocumentId.draft?.error, deleted ? undefined : null);
  }
});

test('cancelled and failed refreshes keep the previous overview and snapshot', async () => {
  for (const fail of [false, true]) {
    const previous = snapshot('previous', 'Previous overview');
    reset(previous);
    store.getState().selectOverview('draft');
    service.refreshSnapshot = async () => { if (fail) throw new Error('Overview unavailable'); return null; };
    await store.getState().refreshSnapshot('draft');
    assert.equal(store.getState().byDocumentId.draft.snapshot, previous);
    assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
    assert.equal(store.getState().byDocumentId.draft.refreshing, false);
  }
});

test('reloading the same checkpoint preserves selection; older checkpoints need no overview', async () => {
  const previous = snapshot('saved', 'Saved overview');
  reset(previous);
  store.getState().selectFeedback('draft', 'saved:why');
  service.loadSnapshot = async () => ({ ...previous });
  await store.getState().loadSnapshot('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'saved:why' });
  reset();
  service.loadSnapshot = async () => snapshot('legacy', undefined);
  await store.getState().loadSnapshot('draft');
  store.getState().selectOverview('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'legacy:why' });
});

test('documents have independent selections; invalid feedback cannot replace the current view', () => {
  reset(snapshot('saved', 'Overview'));
  store.setState({ byDocumentId: { ...store.getState().byDocumentId,
    other: { ...empty(), snapshot: snapshot('other', 'Other overview') },
  } });
  store.getState().selectFeedback('draft', 'saved:why');
  store.getState().selectOverview('other');
  store.getState().selectFeedback('draft', 'unknown');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'saved:why' });
  assert.deepEqual(store.getState().byDocumentId.other.selection, { kind: 'overview' });
  store.getState().selectFeedback('draft');
  assert.equal(store.getState().byDocumentId.draft.selection, null);
});

test('feedback status changes only clear the matching selected feedback', async () => {
  reset(snapshot('saved', 'Overview'));
  service.setFeedbackStatus = async (id, status) => ({ id, snapshotId: 'saved', status });
  store.getState().selectOverview('draft');
  await store.getState().setFeedbackStatus('draft', 'unrelated', 'dismissed');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
  store.getState().selectFeedback('draft', 'saved:why');
  await store.getState().setFeedbackStatus('draft', 'unrelated', 'dismissed');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'saved:why' });
  await store.getState().setFeedbackStatus('draft', 'saved:why', 'dismissed');
  assert.equal(store.getState().byDocumentId.draft.selection, null);
});

test('new checkpoints select overview or the matching perspective without a second selection', async () => {
  reset(snapshot('previous', undefined));
  store.getState().selectFeedback('draft', 'previous:why');
  service.loadSnapshot = async () => snapshot('next', undefined);
  await store.getState().loadSnapshot('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'feedback', feedbackId: 'next:why' });
  service.refreshSnapshot = async () => snapshot('new', 'Updated overview');
  await store.getState().refreshSnapshot('draft');
  assert.deepEqual(store.getState().byDocumentId.draft.selection, { kind: 'overview' });
});

test('refresh completion does not depend on a mode change during the run', async () => {
  reset();
  const pending = deferred();
  service.refreshSnapshot = () => pending.promise;
  const refresh = store.getState().refreshSnapshot('draft');
  await new Promise(setImmediate);
  settings.setState({ workingMode: 'guided', changing: false });
  pending.resolve(snapshot('new', 'Updated overview'));
  await refresh;
  assert.equal(store.getState().byDocumentId.draft.refreshing, true);
  await new Promise((resolve) => setTimeout(resolve, 750));
  assert.equal(store.getState().byDocumentId.draft.refreshing, false);
});

test('a completed analysis preloads the highest-ranked self-guided opening', async () => {
  reset();
  const calls = [];
  service.refreshSnapshot = async () => snapshot('new', 'Overview');
  service.loadConversation = async (documentId, snapshotId, context) => {
    calls.push({ documentId, snapshotId, context });
    return {
      id: 'conversation:why', documentId, snapshotId, context,
      messages: [{ id: 'opening', role: 'assistant', text: 'Examine the causal claim.', snapshotId }],
      revealedMessageIds: [], createdAt: 'now', updatedAt: 'now',
    };
  };
  await store.getState().refreshSnapshot('draft');
  assert.deepEqual(calls, [{
    documentId: 'draft', snapshotId: 'new', context: { kind: 'perspective', perspective: 'why' },
  }]);
  assert.equal(
    store.getState().byDocumentId.draft.conversationByContext['perspective:why'].messages[0].text,
    'Examine the causal claim.',
  );
});

test('a self-guided turn finishes in its source conversation after marker navigation', async () => {
  const current = {
    ...snapshot('saved', undefined),
    feedbackItems: [
      { id: 'saved:why', layer: 'cause', cause: 'why', status: 'active', rank: 1 },
      { id: 'saved:how', layer: 'cause', cause: 'how', status: 'active', rank: 2 },
    ],
  };
  reset(current);
  const firstContext = { kind: 'perspective', perspective: 'why' };
  const secondContext = { kind: 'perspective', perspective: 'how' };
  await store.getState().loadConversation('draft', 'saved', firstContext);
  const pending = deferred();
  let calls = 0;
  service.continueConversation = async () => { calls += 1; return pending.promise; };
  store.getState().setDraftInput('draft', 'perspective:why', 'What should change?');
  const request = store.getState().continueConversation(
    'draft', 'saved', firstContext, 'What should change?',
  );
  await new Promise(setImmediate);
  store.getState().selectFeedback('draft', 'saved:how');
  await store.getState().continueConversation('draft', 'saved', secondContext, 'Competing turn');
  assert.equal(calls, 1);
  assert.deepEqual(store.getState().byDocumentId.draft.selection, {
    kind: 'feedback', feedbackId: 'saved:how',
  });
  pending.resolve({
    id: 'conversation:why', documentId: 'draft', snapshotId: 'saved', context: firstContext,
    messages: [
      { id: 'opening', role: 'assistant', text: 'Start here.', snapshotId: 'saved' },
      { id: 'user', role: 'user', text: 'What should change?', snapshotId: 'saved' },
      { id: 'reply', role: 'assistant', text: 'Clarify the mechanism.', snapshotId: 'saved' },
    ],
    revealedMessageIds: [], createdAt: 'now', updatedAt: 'later',
  });
  await request;
  assert.equal(
    store.getState().byDocumentId.draft.conversationByContext['perspective:why'].messages.at(-1).text,
    'Clarify the mechanism.',
  );
  assert.equal(conversationRuns.getState().activeByDocumentId.draft, undefined);
});

test('cancelling a self-guided turn restores unpublished text to its composer', async () => {
  reset(snapshot('saved', undefined));
  const context = { kind: 'perspective', perspective: 'why' };
  await store.getState().loadConversation('draft', 'saved', context);
  const pending = deferred();
  service.continueConversation = async () => pending.promise;
  service.cancelAnalysis = async (_, runId) => {
    assert.match(runId, /^feedback:/);
    pending.resolve(null);
    return true;
  };
  const request = store.getState().continueConversation(
    'draft', 'saved', context, 'Keep this question.',
  );
  await new Promise(setImmediate);
  await store.getState().cancelConversation('draft', 'perspective:why');
  await request;
  const entry = store.getState().byDocumentId.draft;
  assert.equal(entry.draftInputByContext['perspective:why'], 'Keep this question.');
  assert.equal(entry.conversationByContext['perspective:why'].messages.length, 1);
  assert.equal(entry.conversationRunByContext['perspective:why'], undefined);
});

test('a new analysis waits for the active conversation turn to stop', async () => {
  reset(snapshot('saved', undefined));
  const context = { kind: 'perspective', perspective: 'why' };
  await store.getState().loadConversation('draft', 'saved', context);
  const pending = deferred();
  const events = [];
  service.continueConversation = async () => pending.promise;
  service.cancelAnalysis = async (_, runId) => {
    events.push(`cancel:${runId.split(':')[0]}`);
    pending.resolve(null);
    return true;
  };
  service.refreshSnapshot = async () => {
    events.push('refresh');
    return snapshot('new', 'New overview');
  };
  const turn = store.getState().continueConversation(
    'draft', 'saved', context, 'Question before reanalysis.',
  );
  await new Promise(setImmediate);
  await store.getState().refreshSnapshot('draft');
  await turn;
  assert.deepEqual(events, ['cancel:feedback', 'refresh']);
  assert.equal(store.getState().byDocumentId.draft.snapshot.id, 'new');
});
