import { Extension, type Editor } from '@tiptap/core';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import { Decoration, DecorationSet } from '@tiptap/pm/view';

const paragraphHighlightKey = new PluginKey<DecorationSet>('paragraphHighlight');

export const ParagraphHighlightExtension = Extension.create({
  name: 'paragraphHighlight',
  addProseMirrorPlugins() {
    return [new Plugin<DecorationSet>({
      key: paragraphHighlightKey,
      state: {
        init: () => DecorationSet.empty,
        apply(transaction, current) {
          const indices = transaction.getMeta(paragraphHighlightKey) as number[] | undefined;
          if (indices !== undefined) {
            const selected = new Set(indices);
            const decorations: Decoration[] = [];
            transaction.doc.forEach((node, offset, index) => {
              if (selected.has(index)) {
                decorations.push(Decoration.node(offset, offset + node.nodeSize, {
                  class: 'paragraph-reference-highlight',
                }, { paragraphIndex: index }));
              }
            });
            return DecorationSet.create(transaction.doc, decorations);
          }
          return transaction.docChanged ? DecorationSet.empty : current;
        },
      },
      props: { decorations: (state) => paragraphHighlightKey.getState(state) },
      view(view) {
        const ownerDocument = view.dom.ownerDocument;
        const clear = () => {
          if (!paragraphHighlightKey.getState(view.state)?.find().length) return;
          view.dispatch(view.state.tr.setMeta(paragraphHighlightKey, []).setMeta('addToHistory', false));
        };
        // Capture clears the old target before a reference click sets a new one.
        ownerDocument.addEventListener('click', clear, true);
        return {
          update(view) {
            const indices = new Set(paragraphHighlightKey.getState(view.state)?.find()
              .map((decoration) => decoration.spec.paragraphIndex));
            // Update only presentation, preserving widgets and their review controls
            // during capture-phase dismissal of the previous reference highlight.
            view.dom.querySelectorAll<HTMLElement>('[data-revision-source-index]').forEach((preview) => {
              preview.querySelector('[data-revision-text]')?.classList.toggle(
                'paragraph-reference-highlight', indices.has(Number(preview.dataset.revisionSourceIndex)),
              );
            });
          },
          destroy: () => ownerDocument.removeEventListener('click', clear, true),
        };
      },
    })];
  },
});

export function revealParagraphs(editor: Editor, indices: number[]): boolean {
  const elementFor = (index: number) => editor.view.dom.querySelector<HTMLElement>(
    `[data-revision-source-index="${index}"]`,
  ) ?? editor.view.dom.querySelector<HTMLElement>(`[data-feedback-block-index="${index}"]`);
  if (!indices.length || indices.some((index) => !elementFor(index))) return false;
  editor.view.dispatch(editor.state.tr
    .setMeta(paragraphHighlightKey, indices)
    .setMeta('addToHistory', false));
  // Resolve from the updated view so navigation always uses the current preview.
  elementFor(indices[0])?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  return true;
}
