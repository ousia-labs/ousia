import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';

const bundle = await build({
  stdin: { contents: `
    export * from './src/draft/documentLinks';
    export { markdownToEditorHtml } from './src/draft/markdown';
    export * from './src/app/workspaceNavigation';
    export { useAnalysisStore, emptyAnalysisDocumentState } from './src/stores/analysisStore';
    export { useWorkspaceStore } from './src/stores/workspaceStore';
    export { useDocumentStore } from './src/stores/documentStore';
    export { useSettingsStore } from './src/stores/settingsStore';
    export { useGuidedStore } from './src/stores/guidedStore';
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
const { documentAction, allowedEditorUri, handleDocumentLink, markdownToEditorHtml,
  openWorkspaceView, openDocumentAction, selectedWorkspaceView, useAnalysisStore: analysis,
  emptyAnalysisDocumentState: empty, useWorkspaceStore: workspace,
  useDocumentStore: documents, useSettingsStore: settings,
  useGuidedStore: guided, settingsService: service } =
  await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString('base64')}`);

test('only the exact navigation destinations render as links', () => {
  for (const action of ['overview', 'feedback', 'guided', 'new-document', 'settings', 'new-branch',
    'why', 'what', 'needs', 'how', 'coherence', 'cohesion']) {
    const prefix = ['why', 'what', 'needs', 'how', 'coherence', 'cohesion'].includes(action) ? 'feedback:' : '';
    const href = `ousia:${prefix}${action}`;
    assert.equal(documentAction(href), action);
    assert.equal(allowedEditorUri(href, () => false), true);
    assert.equal(markdownToEditorHtml(`Read [this part](${href}).`),
      `<p>Read <a href="${href}">this part</a>.</p>`);
  }
  for (const href of ['ousia:analyze', 'ousia:overview?document=other', 'ousia://guided',
    'OUSIA:guided', 'ousia:delete', 'ousia:overview/', 'ousia:feedback:missing',
    'ousia:feedback:why?document=other', 'ousia:settings/']) {
    assert.equal(documentAction(href), null);
    assert.equal(allowedEditorUri(href, () => true), false);
    assert.ok(!markdownToEditorHtml(`[Read](${href})`).includes('<a '));
  }
  assert.equal(allowedEditorUri('https://example.com', () => true), true);
  assert.equal(allowedEditorUri('javascript:alert(1)', () => false), false);
  assert.equal(markdownToEditorHtml('[Website](https://example.com)'),
    '<p><a href="https://example.com">Website</a></p>');
});

test('section headings and emphasized perspectives retain normal Markdown link styling', () => {
  assert.equal(markdownToEditorHtml('## [Overview](ousia:overview)'),
    '<h2><a href="ousia:overview">Overview</a></h2>');
  assert.equal(markdownToEditorHtml('**[Purpose](ousia:feedback:why)**'),
    '<p><strong><a href="ousia:feedback:why">Purpose</a></strong></p>');
});

test('nested emphasis and exact inline formatting tags render safely', () => {
  assert.equal(markdownToEditorHtml('<u>***word***</u>'), '<p><u><em><strong>word</strong></em></u></p>');
  assert.equal(markdownToEditorHtml('<span data-ousia-subtitle>*word*</span>'),
    '<h2><em>word</em></h2>');
  assert.equal(markdownToEditorHtml('Around <span data-ousia-subtitle>word</span> safely.'),
    '<h2>Around word safely.</h2>');
  assert.equal(markdownToEditorHtml('## *Subtitle*\n\nParagraph.'), '<h2><em>Subtitle</em></h2><p>Paragraph.</p>');
  assert.equal(markdownToEditorHtml('##'), '<h2></h2>');
  assert.equal(markdownToEditorHtml('`<span data-ousia-subtitle>literal</span>`'),
    '<p><code>&lt;span data-ousia-subtitle&gt;literal&lt;/span&gt;</code></p>');
  assert.equal(markdownToEditorHtml('\\<span data-ousia-subtitle\\>literal\\</span\\>'),
    '<p>&lt;span data-ousia-subtitle&gt;literal&lt;/span&gt;</p>');
  for (const source of ['<u onclick="alert(1)">word</u>', '<span data-ousia-subtitle style="display:none">word</span>',
    '<script>alert(1)</script>', '<img src=x onerror=alert(1)>', '[word](javascript:alert(1))', '[word](data:text/html,unsafe)']) {
    const html = markdownToEditorHtml(source);
    assert.ok(!/<(?:script|img|u\s|span\s[^>]*style|a\s)/.test(html), html);
  }
  assert.equal(markdownToEditorHtml('\\<u\\>literal\\</u\\>'), '<p>&lt;u&gt;literal&lt;/u&gt;</p>');
});

test('internal clicks stay in the app, while selecting text and web clicks do not activate actions', () => {
  class Target {
    constructor(href) { this.href = href; }
    closest() { return this; }
    getAttribute() { return this.href; }
  }
  const previous = globalThis.Element;
  globalThis.Element = Target;
  try {
    const calls = [];
    let collapsed = true;
    let prevented = false;
    const root = { contains: () => true, ownerDocument: { getSelection: () => ({ isCollapsed: collapsed }) } };
    const event = { target: new Target('ousia:guided'), button: 0,
      preventDefault: () => { prevented = true; } };
    assert.equal(handleDocumentLink(event, root, (action) => calls.push(action)), true);
    assert.equal(prevented, true);
    assert.deepEqual(calls, ['guided']);
    collapsed = false;
    handleDocumentLink(event, root, (action) => calls.push(action));
    collapsed = true;
    handleDocumentLink({ ...event, altKey: true }, root, (action) => calls.push(action));
    handleDocumentLink({ ...event, button: 1 }, root, (action) => calls.push(action));
    handleDocumentLink({ ...event, target: new Target('ousia:delete') }, root, (action) => calls.push(action));
    assert.deepEqual(calls, ['guided']);
    prevented = false;
    assert.equal(handleDocumentLink({ ...event, target: new Target('https://example.com') }, root), false);
    assert.equal(prevented, false);
  } finally {
    if (previous === undefined) delete globalThis.Element;
    else globalThis.Element = previous;
  }
});

const snapshot = { id: 'saved', overview: 'Overview', feedbackItems: [] };
function reset(saved = snapshot) {
  documents.setState({ currentDocumentId: 'intro', mutatingDocumentId: null, documentList: [] });
  settings.setState({ workingMode: 'guided', changing: false });
  guided.setState({ byDocumentId: {}, start: async () => {} });
  workspace.setState({ panelOpen: false, panelUiStateById: {} });
  analysis.setState({ byDocumentId: { intro: { ...empty(), snapshot: saved, loading: false } } });
  service.setWorkingMode = async (_id, mode) => mode;
}

test('links and tabs share view selection across open, closed, and Guided panels', async () => {
  reset();
  assert.equal(await openWorkspaceView('intro', 'overview'), 'opened');
  assert.equal(workspace.getState().panelOpen, true);
  assert.equal(selectedWorkspaceView(settings.getState().workingMode,
    analysis.getState().byDocumentId.intro.selection?.kind === 'overview'), 'overview');
  assert.equal(await openWorkspaceView('intro', 'feedback'), 'opened');
  assert.equal(settings.getState().workingMode, 'feedback');
  assert.notEqual(analysis.getState().byDocumentId.intro.selection?.kind, 'overview');
  assert.equal(selectedWorkspaceView('feedback', false), 'feedback');
  const prepared = [];
  guided.setState({ start: async (...args) => { prepared.push(args); } });
  assert.equal(await openWorkspaceView('intro', 'guided'), 'opened');
  assert.equal(selectedWorkspaceView(settings.getState().workingMode, false), 'guided');
  assert.deepEqual(prepared, [['intro', 'saved']]);
});

test('unavailable analysis and busy operations do not open panels or trigger inference', async () => {
  reset(null);
  assert.equal(await openWorkspaceView('intro', 'guided'), 'unavailable');
  assert.equal(workspace.getState().panelOpen, false);
  reset({ ...snapshot, overview: null });
  assert.equal(await openWorkspaceView('intro', 'overview'), 'unavailable');
  assert.equal(workspace.getState().panelOpen, false);
  reset();
  settings.setState({ changing: true });
  assert.equal(await openWorkspaceView('intro', 'feedback'), 'ignored');
  assert.equal(workspace.getState().panelOpen, false);
});

test('late mode changes cannot open a panel on a different document', async () => {
  reset();
  let resolve;
  service.setWorkingMode = () => new Promise((done) => { resolve = done; });
  const pending = openWorkspaceView('intro', 'feedback');
  documents.setState({ currentDocumentId: 'other' });
  settings.setState({ workingMode: 'guided' });
  resolve('feedback');
  assert.equal(await pending, 'ignored');
  assert.equal(workspace.getState().panelOpen, false);
  assert.equal(settings.getState().workingMode, 'guided');
});

test('perspective links select the current snapshot item instead of retaining previous selection', async () => {
  const names = ['why', 'what', 'needs', 'how', 'coherence', 'cohesion'];
  const items = names.map((name, index) => ({ id: `current-${name}`, status: 'active',
    layer: index < 4 ? 'cause' : 'document', cause: index < 4 ? name : null,
    documentKind: index >= 4 ? name : null }));
  reset({ ...snapshot, feedbackItems: items });
  for (const name of names) {
    assert.equal(await openWorkspaceView('intro', 'feedback', name), 'opened');
    assert.equal(analysis.getState().byDocumentId.intro.selection.feedbackId, `current-${name}`);
  }
  reset({ ...snapshot, feedbackItems: [{ ...items[0], status: 'dismissed' }] });
  assert.equal(await openWorkspaceView('intro', 'feedback', 'why'), 'unavailable');
  assert.equal(workspace.getState().panelOpen, false);
});

test('snapshot replacement during mode switching cannot select stale feedback', async () => {
  reset({ ...snapshot, feedbackItems: [{ id: 'old-why', status: 'active', layer: 'cause', cause: 'why' }] });
  let resolve;
  service.setWorkingMode = () => new Promise(done => { resolve = done; });
  const pending = openWorkspaceView('intro', 'feedback', 'why');
  analysis.setState({ byDocumentId: { intro: { ...empty(), snapshot: { ...snapshot, id: 'new' } } } });
  resolve('feedback');
  assert.equal(await pending, 'ignored');
  assert.equal(workspace.getState().panelOpen, false);
});

test('settings and creation links open the existing dialogs without requiring analysis', async () => {
  reset(null);
  const calls = [];
  const dialogs = { settings: () => calls.push('settings'), newDocument: () => calls.push('document'),
    newBranch: id => calls.push(`branch:${id}`) };
  for (const action of ['settings', 'new-document', 'new-branch']) {
    assert.equal(await openDocumentAction('intro', action, dialogs), 'opened');
  }
  assert.deepEqual(calls, ['settings', 'document', 'branch:intro']);
  assert.equal(workspace.getState().panelOpen, false);
  documents.setState({ mutatingDocumentId: 'intro' });
  assert.equal(await openDocumentAction('intro', 'new-branch', dialogs), 'ignored');
  documents.setState({ mutatingDocumentId: null, currentDocumentId: 'other' });
  assert.equal(await openDocumentAction('intro', 'settings', dialogs), 'ignored');
  assert.equal(calls.length, 3);
});
