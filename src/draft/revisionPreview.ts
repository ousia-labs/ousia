import { Extension, type Editor } from '@tiptap/core';
import { ReactRenderer } from '@tiptap/react';
import { DOMParser as ProseMirrorDOMParser, type Node as DocumentNode } from '@tiptap/pm/model';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import { Decoration, DecorationSet } from '@tiptap/pm/view';
import i18n from '../i18n';
import type { GuidedProposal, ParagraphEdit, ParagraphMove } from '../types/guided';
import { proposedRevisionDiff } from './revisionDiff';
import { paragraphMovePositions } from './revisionMoves';
import { markdownToEditorHtml } from './markdown';
import { RevisionControls } from './RevisionControls';

export type RevisionDisplay = 'proposed' | 'original';

export interface RevisionPreviewState {
  key: string;
  previews: RevisionPreviewUnit[];
}

export interface RevisionPreviewUnit {
  key: string;
  documentId: string;
  proposal: GuidedProposal;
  canKeep: boolean;
  readOnly: boolean;
  firstBodyOperationId: string | null;
  display: RevisionDisplay;
  onDisplayChange: (display: RevisionDisplay) => void;
}

export const revisionPreviewKey = new PluginKey<RevisionPreviewState | null>('revisionPreview');

interface ParagraphPosition {
  id: string;
  index: number;
  text: string;
  from: number;
  to: number;
}

function paragraphPositions(document: DocumentNode) {
  const result: ParagraphPosition[] = [];
  document.forEach((node, offset, index) => {
    if (node.textContent.trim() || ['bulletList', 'orderedList'].includes(node.type.name)) {
      result.push({
        id: `p${result.length + 1}`,
        index,
        text: node.textContent,
        from: offset,
        to: offset + node.nodeSize,
      });
    }
  });
  if (!result.length && document.firstChild?.isTextblock) {
    result.push({ id: 'p1', index: 0, text: '', from: 0, to: document.firstChild.nodeSize });
  }
  return result;
}

function locateParagraph(editor: Editor, positions: ParagraphPosition[], id: string, markdown: string) {
  const source = new DOMParser().parseFromString(markdownToEditorHtml(markdown), 'text/html');
  const expected = ProseMirrorDOMParser.fromSchema(editor.schema).parse(source.body).textContent;
  const addressed = positions.find((entry) => entry.id === id);
  if (addressed?.text === expected) return addressed;
  const exact = positions.filter((entry) => entry.text === expected);
  return exact.length === 1 ? exact[0] : undefined;
}

const controls = new WeakMap<Node, ReactRenderer>();

function previewWrapper(editor: Editor, config: RevisionPreviewUnit, showActions: boolean, sourceIndex?: number) {
  const wrapper = document.createElement('div');
  wrapper.dataset.revisionProposal = config.proposal.id;
  if (sourceIndex !== undefined) wrapper.dataset.revisionSourceIndex = String(sourceIndex);
  wrapper.contentEditable = 'false';
  wrapper.className = 'revision-preview relative my-3 text-[1.05rem] leading-8 text-neutral-900';
  if (showActions) {
    const renderer = new ReactRenderer(RevisionControls, {
      editor,
      props: { documentId: config.documentId, proposalId: config.proposal.id,
        canKeep: config.canKeep, readOnly: config.readOnly,
        display: config.display, onDisplayChange: config.onDisplayChange },
    });
    controls.set(wrapper, renderer);
    wrapper.append(renderer.element);
  }
  return wrapper;
}

function renderEditText(container: HTMLElement, edit: ParagraphEdit, display: RevisionDisplay) {
  if (display === 'original') {
    if (edit.kind !== 'replace') {
      container.hidden = true;
      return;
    }
    container.textContent = edit.expected;
    return;
  }
  if (edit.kind !== 'replace') {
    const added = document.createElement('mark');
    added.textContent = edit.replacement;
    added.className = 'bg-control-hover text-inherit';
    container.append(added);
    return;
  }
  for (const segment of proposedRevisionDiff(edit.expected, edit.replacement)) {
    const element = segment.kind === 'added'
      ? document.createElement('mark')
      : document.createElement('span');
    element.textContent = segment.text;
    if (segment.kind === 'added') {
      element.className = 'bg-control-hover text-inherit';
    }
    container.append(element);
  }
}

function editPreviewWidget(
  editor: Editor,
  config: RevisionPreviewUnit,
  edit: ParagraphEdit,
  showActions: boolean,
  sourceIndex: number | undefined,
) {
  const wrapper = previewWrapper(editor, config, showActions, sourceIndex);
  const body = document.createElement('div');
  body.dataset.revisionText = '';
  body.className = 'whitespace-pre-wrap break-words';
  renderEditText(body, edit, config.display);
  wrapper.append(body);
  return wrapper;
}

function movePreviewWidget(
  editor: Editor,
  config: RevisionPreviewUnit,
  movement: ParagraphMove,
  direction: 'up' | 'down',
  showActions: boolean,
  sourceIndex: number,
) {
  const wrapper = previewWrapper(editor, config, showActions, sourceIndex);
  if (config.display === 'proposed') {
    const arrow = document.createElement('span');
    arrow.className = 'absolute -left-8 top-1/2 -translate-y-1/2 text-lg font-normal text-neutral-400';
    arrow.textContent = direction === 'up' ? '↑' : '↓';
    arrow.setAttribute('aria-hidden', 'true');
    const description = document.createElement('span');
    description.className = 'sr-only';
    description.textContent = i18n.t(direction === 'up' ? 'guided.movedUp' : 'guided.movedDown');
    wrapper.append(arrow, description);
  }
  const body = document.createElement('div');
  body.dataset.revisionText = '';
  body.className = 'whitespace-pre-wrap break-words';
  body.textContent = movement.expected;
  wrapper.append(body);
  return wrapper;
}

function proposalDecorations(editor: Editor, documentNode: DocumentNode, config: RevisionPreviewUnit) {
  if (!matchesReviewable(config.proposal)) return [];
  const positions = paragraphPositions(documentNode);
  const result: Decoration[] = [];
  const movePositions = new Map(
    paragraphMovePositions(config.proposal).map((movement) => [movement.paragraphId, movement]),
  );

  config.proposal.moves.forEach((movement, index) => {
    const source = locateParagraph(editor, positions, movement.paragraphId, movement.expected);
    const target = locateParagraph(
      editor,
      positions,
      movement.targetParagraphId,
      movement.targetExpected,
    );
    const position = movePositions.get(movement.paragraphId);
    if (!source || !target || !position) return;
    const at = config.display === 'original'
      ? source.from
      : movement.placement === 'before' ? target.from : target.to;
    const side = config.display === 'original'
      ? -1
      : movement.placement === 'before' ? -100 + index : 100 - index;
    result.push(Decoration.widget(
      at,
      () => movePreviewWidget(
        editor,
        config,
        movement,
        position.toIndex < position.fromIndex ? 'up' : 'down',
        config.firstBodyOperationId === `move:${movement.paragraphId}`,
        source.index,
      ),
      { side, key: `${config.key}:move:${movement.paragraphId}:${config.display}:${source.index}`,
        destroy: (node) => controls.get(node)?.destroy() },
    ));
    result.push(Decoration.node(source.from, source.to, {
      class: 'revision-preview-source',
      contenteditable: 'false',
    }));
    result.push(Decoration.node(target.from, target.to, {
      class: 'revision-preview-target',
      contenteditable: 'false',
    }));
  });

  config.proposal.edits.forEach((edit, index) => {
    if (edit.paragraphId === 'title') return;
    const paragraph = locateParagraph(editor, positions, edit.paragraphId, edit.expected);
    if (!paragraph) return;
    const showActions = config.firstBodyOperationId === `edit:${edit.paragraphId}`;
    const sourceIndex = edit.kind === 'replace' ? paragraph.index : undefined;
    result.push(Decoration.widget(
      edit.kind === 'insert_after' ? paragraph.to : paragraph.from,
      () => editPreviewWidget(editor, config, edit, showActions, sourceIndex),
      {
        side: edit.kind === 'insert_after' ? 200 + index : -200 + index,
        key: `${config.key}:edit:${edit.paragraphId}:${config.display}:${sourceIndex}`,
        destroy: (node) => controls.get(node)?.destroy(),
      },
    ));
    result.push(Decoration.node(paragraph.from, paragraph.to, {
      class: edit.kind === 'replace' ? 'revision-preview-source' : 'revision-preview-target',
      contenteditable: 'false',
    }));
  });
  return result;
}

function matchesReviewable(proposal: GuidedProposal) {
  return proposal.status === 'pending' || proposal.status === 'stale';
}

export function createRevisionPreviewPlugin(editor: Editor) {
  return new Plugin<RevisionPreviewState | null>({
    key: revisionPreviewKey,
    state: {
      init: () => null,
      apply(transaction, current) {
        const replacement = transaction.getMeta(revisionPreviewKey) as
          RevisionPreviewState | null | undefined;
        return replacement === undefined ? current : replacement;
      },
    },
    props: {
      decorations(state) {
        const config = revisionPreviewKey.getState(state);
        return config ? DecorationSet.create(state.doc,
          config.previews.flatMap((preview) => proposalDecorations(editor, state.doc, preview))) : null;
      },
    },
  });
}

export const RevisionPreviewExtension = Extension.create({
  name: 'revisionPreview',
  addProseMirrorPlugins() { return [createRevisionPreviewPlugin(this.editor)]; },
});

export function setRevisionPreview(editor: Editor, value: RevisionPreviewState | null) {
  if (revisionPreviewKey.getState(editor.state)?.key === value?.key) return;
  editor.view.dispatch(editor.state.tr
    .setMeta(revisionPreviewKey, value)
    .setMeta('addToHistory', false));
}
