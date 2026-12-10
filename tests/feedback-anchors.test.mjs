import assert from 'node:assert/strict';
import test from 'node:test';
import { Schema } from '@tiptap/pm/model';
import { EditorState, TextSelection } from '@tiptap/pm/state';
import { wrapInList } from '@tiptap/pm/schema-list';
import { history, undo, redo } from '@tiptap/pm/history';
import {
  createFeedbackAnchorsPlugin, feedbackAnchorsBelongToSnapshot, feedbackAnchorsKey,
  feedbackBlockIndex,
} from '../src/draft/feedbackAnchors.ts';
import { proposedRevisionDiff, revisionDiff } from '../src/draft/revisionDiff.ts';
import {
  paragraphMovePositions, paragraphTransitionPositions,
} from '../src/draft/revisionMoves.ts';

const schema = new Schema({ nodes: {
  doc: { content: 'block+' },
  bulletList: { content: 'listItem+', group: 'block' },
  orderedList: { content: 'listItem+', group: 'block', attrs: { start: { default: 1 } } },
  listItem: { content: 'paragraph block*' },
  paragraph: { content: 'text*', group: 'block' },
  heading: { content: 'text*', group: 'block', attrs: { level: { default: 2 } } },
  text: { group: 'inline' },
}, marks: { bold: {}, italic: {}, underline: {} } });
const paragraph = (text) => schema.node('paragraph', null, text ? schema.text(text) : null);
const doc = (...texts) => schema.node('doc', null, texts.map(paragraph));
function stateFor(
  source,
  current = source,
  paragraphIndex = 1,
  quote = 'Survey claim.',
  transitions = [],
) {
  return stateForAnchors(
    source,
    current,
    [{ id: 'finding', paragraphIndex, quote }],
    transitions,
  );
}

function stateForAnchors(source, current, anchors, transitions = []) {
  let state = EditorState.create({ doc: current, plugins: [createFeedbackAnchorsPlugin(), history()] });
  return state.apply(state.tr.setMeta(feedbackAnchorsKey, {
    key: 'snapshot', documentId: 'doc', snapshotId: 'snapshot', source, anchors, transitions,
  }).setMeta('addToHistory', false));
}
const selected = (state) => feedbackBlockIndex(state, 'finding');

function moveProposal(before, after, moves, edits = []) {
  return {
    id: 'proposal', messageId: 'message', snapshotId: 'snapshot', status: 'kept',
    before: { title: 'Idea', content: before, revision: 'before' },
    after: { title: 'Idea', content: after, revision: 'after' },
    edits, moves,
  };
}

test('feedback follows its paragraph when a new paragraph is inserted above it', () => {
  let state = stateFor(doc('Introduction.', 'Survey claim.', 'Pilot.'));
  state = state.apply(state.tr.insert(0, paragraph('New note.')));
  assert.equal(selected(state), 2);
});

for (const format of ['bold', 'italic', 'underline']) test(`${format} preserves feedback ranges live, after reopening, and through undo`, () => {
  const source = doc('Introduction.', 'Survey claim.', 'Pilot.');
  let state = stateFor(source);
  const range = feedbackAnchorsKey.getState(state).ranges.get('finding');
  state = state.apply(state.tr.addMark(range.from, range.to, schema.marks[format].create()));
  assert.equal(selected(state), 1);
  assert.deepEqual(feedbackAnchorsKey.getState(state).ranges.get('finding'), range);
  assert.equal(selected(stateFor(source, state.doc)), 1);
  assert.equal(undo(state, transaction => { state = state.apply(transaction); }), true);
  assert.deepEqual(feedbackAnchorsKey.getState(state).ranges.get('finding'), range);
  assert.equal(redo(state, transaction => { state = state.apply(transaction); }), true);
  assert.deepEqual(feedbackAnchorsKey.getState(state).ranges.get('finding'), range);
});

test('heading conversion preserves feedback ranges, block identity, reopening, and undo', () => {
  const source = doc('Introduction.', 'Survey claim.', 'Pilot.');
  let state = stateFor(source);
  const range = feedbackAnchorsKey.getState(state).ranges.get('finding');
  state = state.apply(state.tr.setNodeMarkup(range.from - 1, schema.nodes.heading, { level: 2 }));
  assert.equal(selected(state), 1);
  assert.deepEqual(feedbackAnchorsKey.getState(state).ranges.get('finding'), range);
  assert.equal(selected(stateFor(source, state.doc)), 1);
  assert.equal(undo(state, transaction => { state = state.apply(transaction); }), true);
  assert.equal(state.doc.child(1).type.name, 'paragraph');
  assert.deepEqual(feedbackAnchorsKey.getState(state).ranges.get('finding'), range);
  assert.equal(redo(state, transaction => { state = state.apply(transaction); }), true);
  assert.equal(state.doc.child(1).type.name, 'heading');
});

for (const type of ['bulletList', 'orderedList']) test(`${type} preserves exact feedback offsets live, reopened, and through undo`, () => {
  const source = doc('Introduction.', 'Survey claim.', 'Pilot.');
  let state = stateFor(source);
  const range = feedbackAnchorsKey.getState(state).ranges.get('finding');
  state = state.apply(state.tr.setSelection(TextSelection.create(state.doc, range.from, range.to)));
  assert.equal(wrapInList(schema.nodes[type])(state, tr => { state = state.apply(tr); }), true);
  const check = current => {
    assert.equal(selected(current), 1);
    const tracked = feedbackAnchorsKey.getState(current).ranges.get('finding');
    assert.equal(current.doc.textBetween(tracked.from, tracked.to), 'Survey claim.');
  };
  check(state);
  check(stateFor(source, state.doc));
  assert.equal(undo(state, tr => { state = state.apply(tr); }), true);
  check(state);
  assert.equal(redo(state, tr => { state = state.apply(tr); }), true);
  check(state);
});

test('feedback resolves nested list quotes and spanning items using real positions and one ordinal', () => {
  const item = (...nodes) => schema.node('listItem', null, nodes);
  const nested = schema.node('orderedList', { start: 3 }, [item(paragraph('Été 🌍 : résultat.'))]);
  const list = schema.node('bulletList', null, [item(paragraph('First.')), item(paragraph('Second.'), nested)]);
  const source = schema.node('doc', null, [paragraph('Introduction.'), list, paragraph('Tail.')]);
  for (const quote of ['Second.', 'résultat.', 'First.\nSecond.']) {
    const state = stateFor(source, source, 1, quote);
    assert.equal(selected(state), 1);
    const range = feedbackAnchorsKey.getState(state).ranges.get('finding');
    assert.equal(state.doc.textBetween(range.from, range.to, '\n', '\n'), quote);
  }
  assert.equal(selected(stateFor(source, source, 2, 'Tail.')), 2);
  const current = schema.node('doc', null, [paragraph('New.'), ...source.content.content]);
  const reopened = stateFor(source, current, 1, 'résultat.');
  assert.equal(selected(reopened), 2);
});

test('editing, splitting, and joining a paragraph preserve the quoted passage', () => {
  let state = stateFor(doc('Before. Survey claim.'), undefined, 0);
  state = state.apply(state.tr.insertText('Extra. ', 1));
  assert.equal(selected(state), 0);
  const range = feedbackAnchorsKey.getState(state).ranges.get('finding');
  state = state.apply(state.tr.split(range.from));
  assert.equal(selected(state), 1);
  state = state.apply(state.tr.join(state.doc.child(0).nodeSize));
  assert.equal(selected(state), 0);
});

test('deleting the source detaches feedback and undo restores it', () => {
  const source = doc('Introduction.', 'Survey claim.', 'Pilot.');
  let state = stateFor(source);
  const from = state.doc.child(0).nodeSize;
  state = state.apply(state.tr.delete(from, from + state.doc.child(1).nodeSize));
  assert.equal(selected(state), undefined);
  assert.equal(undo(state, (transaction) => { state = state.apply(transaction); }), true);
  assert.equal(selected(state), 1);
});

test('reopening after an insertion or an edit reattaches from surviving text', () => {
  const source = doc('Introduction.', 'Survey claim.', 'Pilot.');
  assert.equal(selected(stateFor(source, doc('Note.', 'Introduction.', 'Survey claim.', 'Pilot.'))), 2);
  assert.equal(selected(stateFor(source, doc('Introduction.', 'Before: Survey claim. More detail.', 'Pilot.'))), 1);
});

test('context disambiguates repeated paragraphs after reopening', () => {
  const source = doc('Left.', 'Survey claim.', 'Right.', 'Other.', 'Survey claim.', 'Tail.');
  const current = doc('New.', 'Left.', 'Survey claim.', 'Right.', 'Other.', 'Survey claim.', 'Tail.');
  assert.equal(selected(stateFor(source, current)), 2);
});

test('deleted repeated text does not attach to the other occurrence', () => {
  const source = doc('Left.', 'Survey claim.', 'Right.', 'Other.', 'Survey claim.', 'Tail.');
  const current = doc('Left.', 'Right.', 'Other.', 'Survey claim.', 'Tail.');
  assert.equal(selected(stateFor(source, current)), undefined);
  let live = stateFor(source);
  const from = source.child(0).nodeSize;
  live = live.apply(live.tr.delete(from, from + source.child(1).nodeSize));
  assert.equal(selected(live), undefined);
});

test('ambiguous or removed quotations stay detached', () => {
  const source = doc('Introduction.', 'Survey claim.', 'Pilot.');
  assert.equal(selected(stateFor(source, doc('Survey claim.', 'Survey claim.'))), undefined);
  assert.equal(selected(stateFor(source, doc('Introduction.', 'Different claim.', 'Pilot.'))), undefined);
});

test('Unicode offsets and empty inserted paragraphs follow editor positions', () => {
  let state = stateFor(doc('Début 👋.', 'Été 🌍 : résultat.'), undefined, 1, 'résultat.');
  state = state.apply(state.tr.insert(0, paragraph('')));
  assert.equal(selected(state), 2);
  const range = feedbackAnchorsKey.getState(state).ranges.get('finding');
  assert.equal(state.doc.textBetween(range.from, range.to), 'résultat.');
});

test('a replacement snapshot replaces the old feedback ranges', () => {
  let state = stateFor(doc('Introduction.', 'Survey claim.'));
  state = state.apply(state.tr.setMeta(feedbackAnchorsKey, {
    key: 'next', documentId: 'doc', snapshotId: 'next', source: state.doc,
    anchors: [{ id: 'new', paragraphIndex: 0, quote: 'Introduction.' }],
  }));
  assert.equal(selected(state), undefined);
  assert.equal(feedbackBlockIndex(state, 'new'), 0);
});

test('marker ownership ignores transition revisions but rejects stale snapshots', () => {
  const tracked = feedbackAnchorsKey.getState(stateFor(doc('Survey claim.'), undefined, 0));
  assert.equal(feedbackAnchorsBelongToSnapshot(tracked, 'doc', 'snapshot'), true);
  assert.equal(feedbackAnchorsBelongToSnapshot(
    { ...tracked, key: 'snapshot:kept-proposal' },
    'doc',
    'snapshot',
  ), true);
  assert.equal(feedbackAnchorsBelongToSnapshot(tracked, 'doc', 'new-snapshot'), false);
  assert.equal(feedbackAnchorsBelongToSnapshot(tracked, 'other-doc', 'snapshot'), false);
});

test('accepted move metadata reattaches the correct repeated paragraph after reload and undo', () => {
  const beforeText = 'Left.\n\nRepeated.\n\nMiddle.\n\nRepeated.\n\nRight.';
  const afterText = 'Left.\n\nMiddle.\n\nRepeated.\n\nRight.\n\nRepeated.';
  const source = doc('Left.', 'Repeated.', 'Middle.', 'Repeated.', 'Right.');
  const after = doc('Left.', 'Middle.', 'Repeated.', 'Right.', 'Repeated.');
  const proposal = moveProposal(beforeText, afterText, [{
    paragraphId: 'p2', expected: 'Repeated.', targetParagraphId: 'p5',
    targetExpected: 'Right.', placement: 'after',
  }]);
  const positions = paragraphMovePositions(proposal);
  assert.deepEqual(positions, [{ paragraphId: 'p2', fromIndex: 1, toIndex: 4 }]);
  const paragraphs = paragraphTransitionPositions(proposal);
  assert.equal(selected(stateFor(source, after, 1, 'Repeated.')), undefined);
  assert.equal(selected(stateFor(source, after, 1, 'Repeated.', [{
    before: source, after, paragraphs,
  }])), 4);
  assert.equal(selected(stateFor(source, after, 3, 'Repeated.', [{
    before: source, after, paragraphs,
  }])), 2);
  assert.equal(selected(stateFor(source, source, 1, 'Repeated.')), 1);
});

test('move positions account for unrelated edits without losing paragraph identity', () => {
  const before = 'One.\n\nTwo.\n\nThree.\n\nFour.';
  const after = 'Four.\n\nOne.\n\nExpanded.\n\nDetail.\n\nTwo.\n\nThree.';
  const proposal = moveProposal(before, after, [{
    paragraphId: 'p4', expected: 'Four.', targetParagraphId: 'p1',
    targetExpected: 'One.', placement: 'before',
  }], [{
    kind: 'insert_before', paragraphId: 'p2', expected: 'Two.',
    replacement: 'Expanded.\n\nDetail.',
  }]);
  assert.deepEqual(paragraphMovePositions(proposal), [
    { paragraphId: 'p4', fromIndex: 3, toIndex: 0 },
  ]);
});

test('multiple moves targeting one paragraph preserve backend insertion order', () => {
  const proposal = moveProposal(
    'One.\n\nTwo.\n\nThree.\n\nFour.',
    'One.\n\nFour.\n\nThree.\n\nTwo.',
    [
      { paragraphId: 'p3', expected: 'Three.', targetParagraphId: 'p1', targetExpected: 'One.', placement: 'after' },
      { paragraphId: 'p4', expected: 'Four.', targetParagraphId: 'p1', targetExpected: 'One.', placement: 'after' },
    ],
  );
  assert.deepEqual(paragraphMovePositions(proposal), [
    { paragraphId: 'p3', fromIndex: 2, toIndex: 2 },
    { paragraphId: 'p4', fromIndex: 3, toIndex: 1 },
  ]);
});

test('revision previews retain shared words and mark additions and removals', () => {
  assert.deepEqual(
    revisionDiff('The trial is useful.', 'The small trial is decisive.'),
    [
      { kind: 'same', text: 'The ' },
      { kind: 'added', text: 'small ' },
      { kind: 'same', text: 'trial is ' },
      { kind: 'added', text: 'decisive.' },
      { kind: 'removed', text: 'useful.' },
    ],
  );
});

test('proposed revision previews omit removals and preserve only additions and shared text', () => {
  assert.deepEqual(
    proposedRevisionDiff('The trial is useful.', 'The small trial is decisive.'),
    [
      { kind: 'same', text: 'The ' },
      { kind: 'added', text: 'small ' },
      { kind: 'same', text: 'trial is ' },
      { kind: 'added', text: 'decisive.' },
    ],
  );
});

test('large revision previews use a bounded whole-text fallback', () => {
  const before = Array.from({ length: 301 }, () => 'before').join(' ');
  const after = Array.from({ length: 301 }, () => 'after').join(' ');
  assert.deepEqual(revisionDiff(before, after), [
    { kind: 'removed', text: before },
    { kind: 'added', text: after },
  ]);
});


test('document feedback stays separate from paragraph findings', async () => {
  const {
    documentFeedbackItems,
    groupFeedback,
  } = await import('../src/draft/feedbackGroups.ts');
  const findings = Array.from({ length: 100 }, (_, i) => ({
    id: `finding-${i}`, layer: i % 2 ? 'argument' : 'expression', scope: 'text', status: 'active', rank: i + 1,
    anchor: { quote: `Original passage ${i}` },
  }));
  const documents = ['coherence', 'cohesion'].map((documentKind, i) => ({
    id: documentKind, layer: 'document', documentKind, scope: 'document', status: 'active', rank: i + 101,
  }));
  const causes = ['why', 'what', 'needs', 'how'].map((cause, i) => ({
    id: cause, cause, layer: 'cause', scope: 'text', status: 'active', rank: i + 103,
  }));
  const all = [...findings, ...documents, ...causes];
  const [document] = groupFeedback(all, 'document', () => undefined);
  assert.deepEqual(document.items.map((item) => item.id), ['coherence', 'cohesion', 'why', 'what', 'needs', 'how']);
  assert.deepEqual(documentFeedbackItems(document).map((item) => item.id), ['coherence', 'cohesion', 'why', 'what', 'needs', 'how']);
  assert.deepEqual(groupFeedback(all, 'body', () => undefined), []);
  const reattached = groupFeedback(all, 'document', (id) => id === 'finding-0' ? 0 : undefined)[0];
  assert.equal(reattached.items.length, 6);
  assert.equal(groupFeedback(all, 'body', (id) => id === 'finding-0' ? 0 : undefined)[0].items[0].id, 'finding-0');
  assert.equal(all.length, 106);
});

test('document causes retain their semantic order', async () => {
  const { documentFeedbackItems, groupFeedback } = await import('../src/draft/feedbackGroups.ts');
  const items = ['why', 'what', 'needs', 'how'].map((id, rank) => ({
    id, cause: id, rank, layer: 'cause', status: 'active', scope: 'document',
  }));
  const document = groupFeedback(items, 'document', () => 0)[0];
  assert.deepEqual(documentFeedbackItems(document).map((item) => item.id), ['why', 'what', 'needs', 'how']);
  assert.deepEqual(groupFeedback(items, 'body', () => 0), []);
});

test('document toolbar puts coherence and cohesion before causes regardless of rank', async () => {
  const { documentFeedbackItems } = await import('../src/draft/feedbackGroups.ts');
  const items = ['how', 'cohesion', 'why', 'needs', 'coherence', 'what'].map((id, rank) => (
    ['coherence', 'cohesion'].includes(id)
      ? { id, rank, layer: 'document', documentKind: id }
      : { id, rank, layer: 'cause', cause: id }
  ));
  assert.deepEqual(documentFeedbackItems({ key: 'document', items }).map((item) => item.id), [
    'coherence', 'cohesion', 'why', 'what', 'needs', 'how',
  ]);
});
