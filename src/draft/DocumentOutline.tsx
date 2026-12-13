import { useId, useMemo, useRef, useState, type PointerEvent } from 'react';
import type { Editor } from '@tiptap/core';
import type { Transaction } from '@tiptap/pm/state';
import TableOfContents, { type TableOfContentData } from '@tiptap/extension-table-of-contents';
import { ChevronLeft, ListTree } from 'lucide-react';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';
import './documentOutlineStyles.css';
import './subtitleStyles.css';

export function isOutlineOnlyUpdate(transaction: Transaction): boolean {
  const draftKey = (doc: Transaction['doc']) => JSON.stringify(doc.toJSON(), (_key, value) => {
    if (value?.type !== 'heading' || !value.attrs) return value;
    const attrs = { ...value.attrs };
    delete attrs.id;
    delete attrs['data-toc-id'];
    return { ...value, attrs };
  });
  return !transaction.docChanged || draftKey(transaction.before) === draftKey(transaction.doc);
}

export function editorScrollParent(editor: Editor | null): HTMLElement | Window {
  return editor && !editor.isDestroyed
    ? editor.view.dom.closest<HTMLElement>('[data-slot="scroll-area-viewport"]') ?? window
    : window;
}

export function useDocumentOutline() {
  const editorRef = useRef<Editor | null>(null);
  const scrollParentRef = useRef<HTMLElement | Window>(window);
  const [anchors, setAnchors] = useState<TableOfContentData>([]);
  const [widthScale, setWidthScale] = useState(1);
  const extension = useMemo(() => TableOfContents.configure({
    anchorTypes: ['heading'],
    getLevel: () => 1,
    scrollParent: () => {
      if (editorRef.current && !editorRef.current.isDestroyed) {
        scrollParentRef.current = editorScrollParent(editorRef.current);
      }
      // Destruction must detach the listener from the original host, not window.
      return scrollParentRef.current;
    },
    onUpdate: setAnchors,
  }), []);
  return { editorRef, anchors: anchors.filter(anchor => anchor.textContent.trim()), extension,
    widthScale, setWidthScale };
}

export function DocumentOutline({ editor, anchors, widthScale, onWidthScaleChange,
  collapsed, onToggle, label = 'Document outline',
  showLabel = 'Show outline', hideLabel = 'Hide outline' }: {
  editor: Editor; anchors: TableOfContentData; label?: string;
  widthScale: number; onWidthScaleChange: (scale: number) => void;
  collapsed: boolean; onToggle: () => void; showLabel?: string; hideLabel?: string;
}) {
  const outlineId = useId();
  const drag = useRef<{ pointerId: number; x: number; scale: number; baseWidth: number } | null>(null);
  const resize = (scale: number) => onWidthScaleChange(Math.min(2, Math.max(1, scale)));
  const finishResize = (event: PointerEvent<HTMLDivElement>) => {
    if (drag.current?.pointerId !== event.pointerId) return;
    drag.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };
  if (!anchors.length) return null;
  const scrollTo = (target: HTMLElement) => {
    if (editor.isDestroyed) return;
    const parent = editorScrollParent(editor);
    const top = parent instanceof HTMLElement
      ? parent.scrollTop + target.getBoundingClientRect().top - parent.getBoundingClientRect().top - 8
      : window.scrollY + target.getBoundingClientRect().top - 8;
    parent.scrollTo({ top: Math.max(0, top), behavior: 'instant' });
  };
  return <div className="document-outline-column">
    <div className="document-outline-header">
      <TooltipProvider delayDuration={400}>
        <Tooltip>
          <TooltipTrigger asChild>
            <button type="button" className="document-outline-toggle" onClick={onToggle}
              aria-label={collapsed ? showLabel : hideLabel} aria-expanded={!collapsed} aria-controls={outlineId}>
              {collapsed ? <ListTree size={18} aria-hidden="true" /> : <ChevronLeft size={18} aria-hidden="true" />}
            </button>
          </TooltipTrigger>
          <TooltipContent side="right" sideOffset={6}>{collapsed ? showLabel : hideLabel}</TooltipContent>
        </Tooltip>
      </TooltipProvider>
    </div>
    <nav id={outlineId} className="document-outline" aria-label={label} hidden={collapsed}>
      <ol>{anchors.map(anchor => <li key={anchor.id}>
        <button type="button" data-outline-id={anchor.id}
          aria-current={anchor.isActive ? 'location' : undefined}
          onClick={() => scrollTo(anchor.dom)}>{anchor.textContent}</button>
      </li>)}</ol>
    </nav>
    {!collapsed && <div className="document-outline-resize" role="separator" tabIndex={0}
      aria-label={label} aria-controls={outlineId} aria-orientation="vertical"
      aria-valuemin={100} aria-valuemax={200} aria-valuenow={Math.round(widthScale * 100)}
      aria-valuetext={`${Math.round(widthScale * 100)}%`}
      onPointerDown={event => {
        if (event.button !== 0 || !event.isPrimary) return;
        const width = event.currentTarget.parentElement?.getBoundingClientRect().width ?? 0;
        if (!width) return;
        event.preventDefault();
        event.currentTarget.focus();
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { pointerId: event.pointerId, x: event.clientX,
          scale: widthScale, baseWidth: width / widthScale };
      }}
      onPointerMove={event => {
        const current = drag.current;
        if (current?.pointerId === event.pointerId) {
          resize(current.scale + (event.clientX - current.x) / current.baseWidth);
        }
      }}
      onPointerUp={finishResize} onPointerCancel={finishResize} onLostPointerCapture={finishResize}
      onKeyDown={event => {
        const scales: Record<string, number | undefined> = {
          ArrowLeft: widthScale - .1, ArrowRight: widthScale + .1, Home: 1, End: 2,
        };
        const scale = scales[event.key];
        if (scale === undefined) return;
        event.preventDefault();
        resize(scale);
      }}
    />}
  </div>;
}
