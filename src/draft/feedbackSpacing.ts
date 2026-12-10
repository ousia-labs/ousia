import { Extension, type Editor } from '@tiptap/core';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import { Decoration, DecorationSet } from '@tiptap/pm/view';

export interface FeedbackBlockSpacing {
  blockIndex: number;
  paddingTop: number;
  paddingBottom: number;
}

const feedbackSpacingKey = new PluginKey<DecorationSet>('feedbackSpacing');

function decorationsFor(
  documentNode: Parameters<typeof DecorationSet.create>[0],
  spacing: FeedbackBlockSpacing[],
) {
  const byIndex = new Map(spacing.map((entry) => [entry.blockIndex, entry]));
  const decorations: Decoration[] = [];
  documentNode.forEach((node, offset, index) => {
    const entry = byIndex.get(index);
    decorations.push(Decoration.node(offset, offset + node.nodeSize, {
      'data-feedback-block-index': String(index),
      style: entry
        ? `padding-top: ${entry.paddingTop}px; padding-bottom: ${entry.paddingBottom}px;`
        : 'padding-top: 0px; padding-bottom: 0px;',
    }));
  });
  return DecorationSet.create(documentNode, decorations);
}

export const FeedbackSpacingExtension = Extension.create({
  name: 'feedbackSpacing',

  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: feedbackSpacingKey,
        state: {
          init: (_, state) => decorationsFor(state.doc, []),
          apply: (transaction, current) => {
            const spacing = transaction.getMeta(feedbackSpacingKey) as FeedbackBlockSpacing[] | undefined;
            if (spacing) {
              return decorationsFor(transaction.doc, spacing);
            }
            return transaction.docChanged ? decorationsFor(transaction.doc, []) : current;
          },
        },
        props: {
          decorations: (state) => feedbackSpacingKey.getState(state),
        },
      }),
    ];
  },
});

export function setFeedbackBlockSpacing(editor: Editor, spacing: FeedbackBlockSpacing[]) {
  editor.view.dispatch(editor.state.tr.setMeta(feedbackSpacingKey, spacing).setMeta('addToHistory', false));
}
