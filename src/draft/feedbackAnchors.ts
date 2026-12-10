import { Extension, type Editor } from '@tiptap/core';
import type { Node as DocumentNode } from '@tiptap/pm/model';
import { Plugin, PluginKey, type EditorState } from '@tiptap/pm/state';
import type { ParagraphTransitionPosition } from './revisionMoves';
import { feedbackBlocks as blocks, quoteOffsets, quoteRange, type AnchorRange as Range } from './feedbackAnchorBlocks.ts';

export interface AnchorSource {
  id: string;
  paragraphIndex: number;
  quote: string;
}

export interface FeedbackAnchorState {
  key: string;
  documentId: string;
  snapshotId: string;
  source: DocumentNode;
  anchors: AnchorSource[];
  transitions?: FeedbackAnchorTransition[];
  ranges: Map<string, Range | null>;
}

export interface FeedbackAnchorTransition {
  before: DocumentNode;
  after: DocumentNode;
  paragraphs: ParagraphTransitionPosition[];
}

export const feedbackAnchorsKey = new PluginKey<FeedbackAnchorState | null>('feedbackAnchors');

export function feedbackAnchorsBelongToSnapshot(
  anchors: FeedbackAnchorState | null | undefined,
  documentId: string,
  snapshotId: string,
): boolean {
  return anchors?.documentId === documentId && anchors.snapshotId === snapshotId;
}

function occurrences(text: string, quote: string): number[] {
  if (!quote) return [];
  const positions: number[] = [];
  for (let at = text.indexOf(quote); at !== -1; at = text.indexOf(quote, at + 1)) {
    positions.push(at);
  }
  return positions;
}

function locate(source: DocumentNode, current: DocumentNode, anchor: AnchorSource): Range | null {
  const original = blocks(source);
  const originalBlock = original.find((block) => block.index === anchor.paragraphIndex);
  if (!originalBlock) return null;
  const sourceOffsets = occurrences(originalBlock.text, anchor.quote);
  if (sourceOffsets.length !== 1) return null;
  const candidates = blocks(current);
  if (source.eq(current)) {
    return quoteRange(originalBlock, sourceOffsets[0], anchor.quote.length);
  }

  // Match the containing passage first. Neighbouring passages disambiguate
  // repeated paragraphs without trusting their old ordinal position.
  let matches = candidates.filter((block) => block.text === originalBlock.text);
  if (original.filter((block) => block.text === originalBlock.text).length > 1 || matches.length > 1) {
    const previous = original.find((block) => block.index === originalBlock.index - 1)?.text;
    const next = original.find((block) => block.index === originalBlock.index + 1)?.text;
    matches = matches.filter((block) => (
      (previous !== undefined && original.filter((entry) => entry.text === previous).length === 1
        && candidates.find((entry) => entry.index === block.index - 1)?.text === previous)
      || (next !== undefined && original.filter((entry) => entry.text === next).length === 1
        && candidates.find((entry) => entry.index === block.index + 1)?.text === next)
    ));
  }
  if (matches.length === 1) {
    return quoteRange(matches[0], sourceOffsets[0], anchor.quote.length);
  }
  if (matches.length > 1) return null;

  // A surviving unique quotation can reattach an edited or split paragraph.
  // Never transplant a deleted repeated quotation to another occurrence.
  if (original.reduce((count, block) => count + occurrences(block.text, anchor.quote).length, 0) !== 1) {
    return null;
  }
  const quotes = candidates.flatMap(block => occurrences(block.text, anchor.quote)
    .flatMap(offset => { const range = quoteRange(block, offset, anchor.quote.length); return range ? [range] : []; }));
  return quotes.length === 1 ? quotes[0] : null;
}

function anchorAtRange(
  document: DocumentNode,
  range: Range,
  anchor: AnchorSource,
): AnchorSource | null {
  const block = blocks(document).find((entry) => (
    range.from >= entry.from && range.to <= entry.to
  ));
  return block ? { ...anchor, paragraphIndex: block.index } : null;
}

function transitionRange(
  before: DocumentNode,
  after: DocumentNode,
  range: Range,
  anchor: AnchorSource,
  paragraphs: ParagraphTransitionPosition[],
): Range | null {
  const beforeBlock = blocks(before).find((block) => (
    range.from >= block.from && range.to <= block.to
  ));
  if (!beforeBlock) return null;
  const transition = paragraphs.find((paragraph) => paragraph.fromIndex === beforeBlock.index);
  if (!transition) {
    const source = anchorAtRange(before, range, anchor);
    return source ? locate(before, after, source) : null;
  }
  const afterBlock = blocks(after).find((block) => block.index === transition.toIndex);
  if (!afterBlock) return null;
  const offsets = quoteOffsets(beforeBlock, range);
  if (!offsets || afterBlock.text.slice(offsets.start, offsets.end) !== anchor.quote) return null;
  return quoteRange(afterBlock, offsets.start, offsets.end - offsets.start);
}

function locateThroughTransitions(
  source: DocumentNode,
  current: DocumentNode,
  anchor: AnchorSource,
  transitions: FeedbackAnchorTransition[],
) {
  let workingDocument = source;
  let workingAnchor = anchor;
  let range = locate(source, source, anchor);
  if (!range) return null;

  for (const transition of transitions) {
    range = locate(workingDocument, transition.before, workingAnchor);
    if (!range) return null;
    const beforeAnchor = anchorAtRange(transition.before, range, workingAnchor);
    if (!beforeAnchor) return null;
    range = transitionRange(
      transition.before,
      transition.after,
      range,
      beforeAnchor,
      transition.paragraphs,
    );
    if (!range) return null;
    const afterAnchor = anchorAtRange(transition.after, range, beforeAnchor);
    if (!afterAnchor) return null;
    workingDocument = transition.after;
    workingAnchor = afterAnchor;
  }
  return locate(workingDocument, current, workingAnchor);
}

export function createFeedbackAnchorsPlugin() {
  return new Plugin<FeedbackAnchorState | null>({
    key: feedbackAnchorsKey,
    state: {
      init: () => null,
      apply(transaction, current) {
        const replacement = transaction.getMeta(feedbackAnchorsKey) as
          Omit<FeedbackAnchorState, 'ranges'> | null | undefined;
        if (replacement !== undefined) {
          return replacement && {
            ...replacement,
            ranges: new Map(replacement.anchors.map((anchor) => [
              anchor.id,
              locateThroughTransitions(
                replacement.source,
                transaction.doc,
                anchor,
                replacement.transitions ?? [],
              ),
            ])),
          };
        }
        if (!current || !transaction.docChanged) return current;
        const ranges = new Map<string, Range | null>();
        for (const anchor of current.anchors) {
          const range = current.ranges.get(anchor.id);
          let next: Range | null = null;
          if (range) {
            const from = transaction.mapping.mapResult(range.from, 1);
            const to = transaction.mapping.mapResult(range.to, -1);
            if (!from.deletedAcross && !to.deletedAcross && to.pos > from.pos) {
              next = { from: from.pos, to: to.pos };
            }
          }
          // A deletion must not jump to a surviving copy elsewhere. Reattach
          // only a restored source document or a newly restored quotation.
          if (!next && (current.source.eq(transaction.doc)
            || (!range && !locate(current.source, transaction.before, anchor)))) {
            next = locate(current.source, transaction.doc, anchor);
          }
          ranges.set(anchor.id, next);
        }
        return { ...current, ranges };
      },
    },
  });
}

export const FeedbackAnchorsExtension = Extension.create({
  name: 'feedbackAnchors',
  addProseMirrorPlugins: () => [createFeedbackAnchorsPlugin()],
});

export function feedbackBlockIndex(state: EditorState, id: string): number | undefined {
  const tracking = feedbackAnchorsKey.getState(state);
  for (const anchor of tracking?.anchors ?? []) {
    if (anchor.id !== id) continue;
    const range = tracking?.ranges.get(anchor.id);
    if (!range) continue;
    let result: number | undefined;
    state.doc.forEach((node, offset, index) => {
      if (range.from > offset && range.from < offset + node.nodeSize) result = index;
    });
    if (result !== undefined) return result;
  }
  return undefined;
}

export function setFeedbackAnchors(
  editor: Editor,
  value: Omit<FeedbackAnchorState, 'ranges'> | null,
) {
  if (feedbackAnchorsKey.getState(editor.state)?.key === value?.key) return;
  editor.view.dispatch(editor.state.tr
    .setMeta(feedbackAnchorsKey, value)
    .setMeta('addToHistory', false));
}
