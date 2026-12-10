import { useEffect, useMemo, useState } from 'react';
import { createPortal } from 'react-dom';
import { findParentNode, type Editor } from '@tiptap/core';
import { useEditorState } from '@tiptap/react';
import { BubbleMenu, type BubbleMenuProps } from '@tiptap/react/menus';
import { TextSelection } from '@tiptap/pm/state';
import { List, ListOrdered } from 'lucide-react';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';
import './selectionToolbarStyles.css';

type Format = 'bold' | 'italic' | 'underline' | 'subtitle' | 'bulletList' | 'orderedList';
const formats: Format[] = ['bold', 'italic', 'underline', 'subtitle', 'bulletList', 'orderedList'];
const defaultLabels = { bold: 'Bold', italic: 'Italic', underline: 'Underline', subtitle: 'Subtitle',
  bulletList: 'Bullet list', orderedList: 'Numbered list' };
const shortcuts: Record<Format, string> = {
  bold: 'Meta+B Control+B', italic: 'Meta+I Control+I', underline: 'Meta+U Control+U',
  subtitle: 'Meta+Alt+2 Control+Alt+2', bulletList: 'Meta+Shift+8 Control+Shift+8',
  orderedList: 'Meta+Shift+7 Control+Shift+7',
};

function selectionHas(editor: Editor, format: Format): boolean {
  const { doc, selection, schema } = editor.state;
  if (format === 'bulletList' || format === 'orderedList') return editor.isActive(format);
  if (format === 'subtitle') {
    let heading = false;
    doc.nodesBetween(selection.from, selection.to, node => {
      if (node.type === schema.nodes.heading) heading = true;
    });
    return heading;
  }
  const mark = schema.marks[format];
  return Boolean(mark && !selection.empty && doc.rangeHasMark(selection.from, selection.to, mark));
}

function formatAction(editor: Editor, format: Format, can = false) {
  const active = selectionHas(editor, format);
  const chain = can ? editor.can().chain() : editor.chain().focus();
  if (format === 'bulletList') return chain.toggleBulletList();
  if (format === 'orderedList') return chain.toggleOrderedList();
  if (format === 'subtitle') {
    return active ? chain.setParagraph() : chain.setHeading({ level: 2 });
  }
  return active ? chain.unsetMark(format) : chain.setMark(format);
}

function formatEnabled(editor: Editor, format: Format): boolean {
  if (format === 'bulletList' || format === 'orderedList') {
    const { selection, schema } = editor.state;
    const parent = findParentNode(node => ['bulletList', 'orderedList'].includes(node.type.name))(selection);
    const range = selection.$from.blockRange(selection.$to);
    // Tiptap's native type-switch path requires dispatch, so can() otherwise
    // falls through to a wrap check and can incorrectly disable this action.
    if (parent && range && range.depth >= 1 && range.depth - parent.depth <= 1
      && parent.node.type !== schema.nodes[format] && schema.nodes[format].validContent(parent.node.content)) return true;
  }
  return formatAction(editor, format, true).run();
}

const showForText: NonNullable<BubbleMenuProps['shouldShow']> = ({ editor, element, view, state, from, to }) => (
  editor.isEditable
  && !editor.isActive('codeBlock')
  && state.selection instanceof TextSelection
  && !state.selection.empty
  && Boolean(state.doc.textBetween(from, to).trim())
  && (view.hasFocus() || element.contains(element.ownerDocument.activeElement))
  && formats.some(format => formatEnabled(editor, format))
);

export function SelectionToolbar({ editor, labels = defaultLabels, toolbarLabel = 'Text formatting' }: {
  editor: Editor;
  labels?: Record<Format, string>;
  toolbarLabel?: string;
}) {
  const [scrollTarget, setScrollTarget] = useState<HTMLElement | Window>();
  const [portalElement, setPortalElement] = useState<HTMLDivElement | null>(null);
  const controls = useEditorState({ editor, selector: ({ editor }) => formats.map(format => ({
    format, active: selectionHas(editor, format), enabled: formatEnabled(editor, format),
  })) });
  useEffect(() => {
    if (!portalElement || editor.isDestroyed) return;
    setScrollTarget(editor.view.dom.closest<HTMLElement>('[data-slot="scroll-area-viewport"]') ?? window);
  }, [editor, portalElement]);
  const options = useMemo(() => ({
    placement: 'top' as const, strategy: 'fixed' as const, offset: 8,
    flip: { padding: 8 }, shift: { padding: 8 }, scrollTarget,
  }), [scrollTarget]);

  // Tiptap's blur handler checks the menu's parent for related focus targets.
  // A dedicated layer avoids treating every element in body as part of the menu.
  return <>
    {createPortal(<div ref={setPortalElement} className="selection-toolbar-layer" />, document.body)}
    {portalElement && scrollTarget ? (
      <BubbleMenu editor={editor} updateDelay={0} shouldShow={showForText}
        appendTo={portalElement} options={options}>
        <div className="selection-toolbar" data-selection-toolbar role="toolbar" aria-label={toolbarLabel}
          onPointerDown={event => { if (event.button === 0) event.preventDefault(); }}
          onKeyDown={event => {
            if (event.key !== 'Escape') return;
            event.preventDefault();
            editor.chain().focus().setTextSelection(editor.state.selection.to).run();
          }}>
          <TooltipProvider delayDuration={400} disableHoverableContent>
            {controls.map(({ format, active, enabled }) => <Tooltip key={format}>
              <TooltipTrigger asChild>
                <button type="button"
                  aria-label={labels[format]} aria-pressed={active} disabled={!enabled}
                  data-format={format}
                  aria-keyshortcuts={shortcuts[format]} onClick={() => {
                      if (!editor.isEditable || editor.state.selection.empty) return;
                      formatAction(editor, format).command(({ tr }) => {
                        tr.setSelection(TextSelection.near(tr.doc.resolve(tr.selection.to)));
                        return true;
                      }).run();
                    }}>
                  {format === 'bulletList' ? <List aria-hidden="true" />
                    : format === 'orderedList' ? <ListOrdered aria-hidden="true" />
                    : <span aria-hidden="true">{format === 'bold' ? 'B' : format === 'italic' ? 'I' : format === 'underline' ? 'U' : 'T'}</span>}
                </button>
              </TooltipTrigger>
              <TooltipContent className="selection-toolbar-tooltip" side="top" sideOffset={6}>
                {labels[format]}
              </TooltipContent>
            </Tooltip>)}
          </TooltipProvider>
        </div>
      </BubbleMenu>
    ) : null}
  </>;
}
