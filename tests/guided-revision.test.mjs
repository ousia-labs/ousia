import assert from 'node:assert/strict';
import test, { beforeEach } from 'node:test';
import { build } from 'esbuild';

const { outputFiles } = await build({
  stdin: { contents: `
    export { useGuidedStore } from './src/stores/guidedStore';
    export { useDocumentStore } from './src/stores/documentStore';
    export { useSettingsStore } from './src/stores/settingsStore';
    export { useConversationRunStore } from './src/stores/conversationRunStore';
    export { guidedService } from './src/services/guidedService';
    export { analysisService } from './src/services/analysisService';
    export { settingsService } from './src/services/settingsService';
    export { DraftSaveQueue } from './src/draft/saveQueue';
    export { reviewBatch } from './src/draft/revisionReview';
    export { proposedRevisionDiff } from './src/draft/revisionDiff';
  `, resolveDir: process.cwd() },
  bundle: true, platform: 'node', format: 'esm', write: false,
});
const { useGuidedStore: guided, useDocumentStore: documents, useSettingsStore: settings,
  useConversationRunStore: conversationRuns,
  guidedService, analysisService, settingsService, DraftSaveQueue, reviewBatch, proposedRevisionDiff } = await import(
  `data:text/javascript;base64,${Buffer.from(outputFiles[0].text).toString('base64')}`,
);

const revision = (text = 'Current idea', hash = 'r1') => ({ content: text, title: 'Idea', revision: hash });
const state = () => ({ document: revision(), canUndo: false,
  conversation: { id: 'conversation', documentId: 'doc', snapshotId: 'epoch', proposals: [], revealedMessageIds: [],
    messages: [{ id: 'opening', role: 'assistant', text: 'What matters?', snapshotId: 'epoch', origin: 'analysis_update' }] } });
const deferred = () => { let resolve; let reject; const promise = new Promise((yes, no) => { resolve = yes; reject = no; }); return { promise, resolve, reject }; };
const proposal = (id, status = 'pending', messageId = 'reply') => ({
  id, status, messageId, snapshotId: 'epoch', before: revision(), after: revision('Changed', 'r2'),
  edits: [{ kind: 'replace', paragraphId: 'p1', expected: 'Current idea', replacement: 'Changed' }], moves: [],
});

beforeEach(() => {
  guided.setState({ byDocumentId: {} });
  conversationRuns.setState({ activeByDocumentId: {} });
  settings.setState({ workingMode: 'guided', changing: false });
  documents.setState({ currentDocumentId: 'doc', pendingSaveAction: async () => {}, editorBridge: null,
    mutatingDocumentId: null, unsavedDocumentId: null, documentList: [{
      id: 'doc', title: 'Idea', draftNumber: 1, activeBranchId: 'doc',
      branches: [{ id: 'doc', parentId: null, branchNumber: 0, label: null, title: 'Idea', workingMode: 'guided' }],
    }] });
  guidedService.load = async () => state();
  guidedService.prepare = async () => state();
  guidedService.reveal = async () => {};
});

test('saving waits for in-flight writes and uses each returned revision', async () => {
  const first = deferred(); const calls = [];
  const queue = new DraftSaveQueue(revision(), async (content, title, expected) => {
    calls.push({ content, expected });
    if (calls.length === 1) await first.promise;
    return `r${calls.length + 1}`;
  });
  const one = queue.save('First edit', 'Idea');
  const two = queue.save('Second edit', 'Idea');
  await new Promise(setImmediate);
  assert.equal(calls.length, 1);
  first.resolve();
  await Promise.all([one, two, queue.flush()]);
  assert.deepEqual(calls, [{ content: 'First edit', expected: 'r1' }, { content: 'Second edit', expected: 'r2' }]);
});

test('failed saves retain the prior expected revision for retry', async () => {
  let fail = true; const revisions = [];
  const queue = new DraftSaveQueue(revision(), async (_, __, expected) => {
    revisions.push(expected);
    if (fail) throw Error('disk full');
    return 'r2';
  });
  await assert.rejects(queue.save('Edit', 'Idea'));
  fail = false;
  await queue.save('Edit', 'Idea');
  assert.deepEqual(revisions, ['r1', 'r1']);
});

test('restore never starts inference; failed turns retain the written reply', async () => {
  let calls = 0;
  guidedService.turn = async () => { calls++; throw Error('offline'); };
  await guided.getState().load('doc');
  assert.equal(calls, 0);
  guided.getState().setInput('doc', 'Keep the trial small.');
  await guided.getState().send('doc', 'epoch');
  assert.equal(guided.getState().byDocumentId.doc.input, 'Keep the trial small.');
  assert.equal(guided.getState().byDocumentId.doc.runId, null);
  assert.equal(guided.getState().byDocumentId.doc.error, 'offline');
});

test('starting Guided restores its prepared opening without inference', async () => {
  let calls = 0;
  guidedService.turn = async () => { calls++; return state(); };
  await guided.getState().start('doc', 'epoch');
  assert.equal(calls, 0);
  assert.equal(guided.getState().byDocumentId.doc.state.conversation.messages[0].text, 'What matters?');
});

test('partial review leaves remaining paragraphs visible after keep or reject', async () => {
  for (const action of ['keep', 'reject']) {
    const current = state();
    current.conversation.proposals = [proposal('one'), proposal('two')];
    guidedService.load = async () => current;
    await guided.getState().load('doc');
    const next = { ...current, conversation: { ...current.conversation,
      proposals: [proposal('one', action === 'keep' ? 'kept' : 'rejected'), proposal('two')] } };
    guidedService.revise = async () => next;
    await guided.getState().revise('doc', 'one', action);
    const entry = guided.getState().byDocumentId.doc;
    assert.equal(entry.reviewId, 'two');
    assert.deepEqual(reviewBatch(entry.state, entry.reviewId).map((p) => p.id), ['two']);
  }
});

test('re-proposing identical text is reviewable after rejection and reopening', async () => {
  const current = state();
  current.conversation.proposals = [proposal('old', 'rejected', 'old-reply'), proposal('new')];
  guidedService.prepare = async () => current;
  await guided.getState().start('doc', 'epoch');
  assert.equal(guided.getState().byDocumentId.doc.reviewId, 'new');
  assert.deepEqual(reviewBatch(current, null).map((p) => p.id), ['new']);
  guided.getState().forget('doc');
  guidedService.load = async () => current;
  await guided.getState().load('doc');
  assert.equal(guided.getState().byDocumentId.doc.reviewId, 'new');
});

test('late epoch preparation cannot clear a new proposal returned by a turn', async () => {
  const preparing = deferred();
  guidedService.prepare = async () => preparing.promise;
  const start = guided.getState().start('doc', 'epoch');
  const next = state();
  next.conversation.proposals = [proposal('new')];
  guidedService.turn = async () => next;
  guided.getState().setInput('doc', 'Show the rewrite again.');
  await guided.getState().send('doc', 'epoch');
  preparing.resolve(state());
  await start;
  assert.equal(guided.getState().byDocumentId.doc.reviewId, 'new');
});

test('added phrases share one highlight across spaces', () => {
  const diff = proposedRevisionDiff('A plain sentence.', 'A much clearer sentence.');
  assert.equal(diff.map((segment) => segment.text).join(''), 'A much clearer sentence.');
  assert.ok(diff.some((segment) => segment.kind === 'added' && segment.text.includes('much clearer')));
});

test('duplicate sends are excluded and cancellation preserves input', async () => {
  const turn = deferred(); let calls = 0;
  guidedService.turn = async () => { calls++; return turn.promise; };
  analysisService.cancelAnalysis = async (_, runId) => { assert.match(runId, /^guided:/); turn.resolve(null); };
  await guided.getState().load('doc');
  guided.getState().setInput('doc', 'My answer');
  const send = guided.getState().send('doc', 'epoch');
  await new Promise(setImmediate);
  await guided.getState().send('doc', 'epoch');
  await guided.getState().cancel('doc');
  await send;
  assert.equal(calls, 1);
  assert.equal(guided.getState().byDocumentId.doc.input, 'My answer');
});

test('a submitted guided turn completes in its conversation after switching modes', async () => {
  const turn = deferred();
  guidedService.turn = async () => turn.promise;
  await guided.getState().load('doc');
  guided.getState().setInput('doc', 'Keep the launch narrow.');
  const send = guided.getState().send('doc', 'epoch');
  await new Promise(setImmediate);
  settings.setState({ workingMode: 'feedback', changing: false });
  turn.resolve(state());
  await send;
  assert.equal(guided.getState().byDocumentId.doc.input, '');
  assert.equal(guided.getState().byDocumentId.doc.runId, null);
  assert.equal(conversationRuns.getState().activeByDocumentId.doc, undefined);
});

test('acceptance locks the editor, flushes saves, then installs the authoritative revision', async () => {
  const events = [];
  documents.getState().registerPendingSave(async () => { events.push('flush'); });
  documents.getState().registerEditorBridge({ documentId: 'doc', lock: (locked) => events.push(locked ? 'lock' : 'unlock'),
    apply: (document) => events.push(document.revision) });
  guidedService.revise = async () => { events.push('keep'); return { ...state(), document: revision('New idea', 'r2'), canUndo: true }; };
  await guided.getState().load('doc');
  await guided.getState().revise('doc', 'proposal', 'keep');
  assert.deepEqual(events, ['lock', 'flush', 'keep', 'r2', 'unlock']);
  assert.equal(guided.getState().byDocumentId.doc.state.canUndo, true);
});

test('a conflicting proposal never changes the editor', async () => {
  let applied = false;
  documents.getState().registerEditorBridge({ documentId: 'doc', lock: () => {}, apply: () => { applied = true; } });
  guidedService.revise = async () => { throw Error('guided.documentChanged'); };
  await guided.getState().load('doc');
  await guided.getState().revise('doc', 'proposal', 'keep');
  assert.equal(applied, false);
  assert.equal(documents.getState().mutatingDocumentId, null);
  assert.equal(guided.getState().byDocumentId.doc.error, 'guided.documentChanged');
});

test('old loads and deleted ideas cannot receive late turn results', async () => {
  const loading = deferred();
  guidedService.load = () => loading.promise;
  const load = guided.getState().load('doc');
  guided.getState().forget('doc');
  loading.resolve(state());
  await load;
  assert.equal(guided.getState().byDocumentId.doc, undefined);
});

test('branch working mode persists without starting work', async () => {
  let calls = 0;
  settingsService.setWorkingMode = async (documentId, workingMode) => {
    calls++;
    assert.equal(documentId, 'doc');
    return workingMode;
  };
  await settings.getState().setWorkingMode('doc', 'feedback');
  assert.equal(settings.getState().workingMode, 'feedback');
  assert.equal(documents.getState().documentList[0].branches[0].workingMode, 'feedback');
  await guided.getState().start('doc', 'epoch');
  assert.deepEqual(guided.getState().byDocumentId, {});
  assert.equal(calls, 1);
});

test('idea titles propagate across branches while branch labels remain local', () => {
  documents.setState({ documentList: [{
    id: 'doc', title: 'Idea', draftNumber: 1, activeBranchId: 'child',
    branches: [
      { id: 'doc', parentId: null, branchNumber: 0, label: null, title: 'Idea', workingMode: 'guided' },
      { id: 'child', parentId: 'doc', branchNumber: 1, label: 'Village launch', title: 'Idea', workingMode: 'guided' },
    ],
  }] });

  documents.getState().upsertDocument({ id: 'child', title: 'Shared title' });
  documents.getState().updateBranchLabel('child', 'City launch');

  const idea = documents.getState().documentList[0];
  assert.equal(idea.title, 'Shared title');
  assert.deepEqual(idea.branches.map((branch) => branch.title), ['Shared title', 'Shared title']);
  assert.deepEqual(idea.branches.map((branch) => branch.label), [null, 'City launch']);

  documents.getState().updateBranchLabel('child', null);
  assert.deepEqual(documents.getState().documentList[0].branches.map((branch) => branch.label), [null, null]);
});

test('a retry reuses its identity when a completed response was not received', async () => {
  const attempts = [];
  guidedService.turn = async (_, __, requestId) => {
    attempts.push(requestId);
    if (attempts.length === 1) throw Error('reply not received');
    return state();
  };
  await guided.getState().load('doc');
  guided.getState().setInput('doc', 'My answer');
  await guided.getState().send('doc', 'epoch');
  await guided.getState().send('doc', 'epoch');
  assert.equal(attempts.length, 2);
  assert.equal(attempts[0], attempts[1]);
  assert.equal(guided.getState().byDocumentId.doc.input, '');
});

test('a late turn cannot restore a deleted idea in frontend state', async () => {
  const turn = deferred();
  guidedService.turn = () => turn.promise;
  await guided.getState().load('doc');
  guided.getState().setInput('doc', 'An answer');
  const send = guided.getState().send('doc', 'epoch');
  await new Promise(setImmediate);
  guided.getState().forget('doc');
  turn.resolve(state());
  await send;
  assert.equal(guided.getState().byDocumentId.doc, undefined);
});

test('stale loads cannot replace an accepted revision', async () => {
  await guided.getState().load('doc');
  const old = deferred();
  guidedService.load = () => old.promise;
  const load = guided.getState().load('doc');
  guidedService.revise = async () => ({ ...state(), document: revision('Accepted', 'r2'), canUndo: true });
  await guided.getState().revise('doc', 'proposal', 'keep');
  old.resolve(state());
  await load;
  assert.equal(guided.getState().byDocumentId.doc.state.document.revision, 'r2');
});

test('reveal acknowledgements survive a state reload that started earlier', async () => {
  await guided.getState().load('doc');
  const old = deferred();
  guidedService.load = () => old.promise;
  const load = guided.getState().load('doc');
  await guided.getState().reveal('doc', 'opening');
  old.resolve(state());
  await load;
  assert.deepEqual(guided.getState().byDocumentId.doc.state.conversation.revealedMessageIds, ['opening']);
});
