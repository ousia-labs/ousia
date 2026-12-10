import assert from 'node:assert/strict';
import test from 'node:test';
import {
  paragraphReferenceMarkup,
  referencedParagraphIndices,
} from '../src/draft/paragraphReferences.ts';

const reference = {
  id: 'r1',
  documentRevision: 'revision',
  targets: [
    { paragraphId: 'p2', paragraphIndex: 1, text: 'Second.' },
    { paragraphId: 'p3', paragraphIndex: 2, text: 'Third.' },
  ],
};

test('paragraph references resolve at their captured positions', () => {
  assert.deepEqual(
    referencedParagraphIndices(['First.', 'Second.', 'Third.'], reference),
    [1, 2],
  );
});

test('paragraph references follow uniquely moved source text', () => {
  assert.deepEqual(
    referencedParagraphIndices(['Third.', 'First.', 'Second.'], reference),
    [2, 0],
  );
});

test('edited, deleted, or ambiguous paragraph references do not redirect', () => {
  assert.equal(
    referencedParagraphIndices(['First.', 'Changed.', 'Third.'], reference),
    null,
  );
  assert.equal(
    referencedParagraphIndices(['Second.', 'First.', 'Second.', 'Third.'], reference),
    null,
  );
});

test('validated reference links become dedicated inline controls', () => {
  assert.equal(
    paragraphReferenceMarkup(
      'Compare [p2–p3](ousia-ref:r1) with [p9](ousia-ref:unknown).',
      [reference],
    ),
    'Compare <ousia-ref data-id="r1">Second.</ousia-ref> with [p9](ousia-ref:unknown).',
  );
});

test('descriptive reference labels remain unchanged', () => {
  assert.equal(
    paragraphReferenceMarkup(
      'Compare [the proposed second step](ousia-ref:r1).',
      [reference],
    ),
    'Compare <ousia-ref data-id="r1">the proposed second step</ousia-ref>.',
  );
});

test('rendered target normalization resolves Markdown paragraphs', () => {
  const formatted = {
    ...reference,
    targets: [{ paragraphId: 'p2', paragraphIndex: 1, text: 'The *second* point.' }],
  };
  assert.deepEqual(
    referencedParagraphIndices(
      ['First.', 'The second point.'],
      formatted,
      (text) => text.replaceAll('*', ''),
    ),
    [1],
  );
});
