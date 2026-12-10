import { useCallback, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';
import type { Editor } from '@tiptap/core';
import { useTranslation } from 'react-i18next';
import {
  AlignLeft,
  CircleDashed,
  FileText,
  GitMerge,
  Layers,
  Link2Off,
  ListFilter,
  ListX,
  MessageCircleQuestion,
  MoveUpRight,
  PenLine,
  Repeat2,
  Replace,
  Shapes,
  Target,
  Unlink,
  Workflow,
} from 'lucide-react';
import type {
  ArgumentFeedbackKind,
  CauseLens,
  DocumentFeedbackKind,
  ExpressionFeedbackKind,
  FeedbackItem,
} from '../types';
import { useAnalysisPanelState } from '../analysis/useAnalysisPanelState';
import { useAnalysisStore } from '../stores/analysisStore';
import { useWorkspaceStore } from '../stores/workspaceStore';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';
import { setFeedbackBlockSpacing, type FeedbackBlockSpacing } from './feedbackSpacing';
import type { TranslationKey } from '../i18n/catalogs';
import {
  feedbackAnchorsBelongToSnapshot,
  feedbackAnchorsKey,
  feedbackBlockIndex,
} from './feedbackAnchors';
import {
  FEEDBACK_MARKER_GAP,
  documentFeedbackItems,
  feedbackMarkerStackHeight,
  groupFeedback,
  type FeedbackMarkerGroup,
} from './feedbackGroups';

const CAUSE_ICONS: Record<CauseLens, typeof Target> = {
  why: Target,
  what: Shapes,
  needs: Layers,
  how: Workflow,
};

type MarkerKind = ArgumentFeedbackKind | DocumentFeedbackKind | ExpressionFeedbackKind | 'cause' | 'document';

const EXPRESSION_KINDS = new Set<MarkerKind>([
  'buried_point',
  'overloaded_paragraph',
  'overloaded_sentence',
  'abstract_language',
  'repetition',
  'unclear_reference',
  'weak_ordering',
]);

interface PositionedGroup extends FeedbackMarkerGroup {
  top: number;
}

function markerKind(item: FeedbackItem): MarkerKind {
  if (item.layer === 'document') return item.documentKind ?? 'document';
  if (item.layer === 'argument') {
    if (!item.argumentKind) throw new Error(`Argument feedback ${item.id} has no kind.`);
    return item.argumentKind;
  }
  if (item.layer === 'expression') {
    if (!item.expressionKind) throw new Error(`Expression feedback ${item.id} has no kind.`);
    return item.expressionKind;
  }
  return 'cause';
}

function MarkerIcon({ kind }: { kind: MarkerKind }) {
  if (kind === 'coherence') return <GitMerge size={14} />;
  if (kind === 'cohesion') return <AlignLeft size={14} />;
  if (kind === 'missing_premise') return <Link2Off size={14} />;
  if (kind === 'unsupported_claim') return <CircleDashed size={14} />;
  if (kind === 'scope_leap') return <MoveUpRight size={14} />;
  if (kind === 'contradiction') return <ListX size={14} />;
  if (kind === 'circular_support') return <Repeat2 size={14} />;
  if (kind === 'unanswered_objection') return <MessageCircleQuestion size={14} />;
  if (kind === 'meaning_shift') return <Replace size={14} />;
  if (kind === 'irrelevant_support') return <Unlink size={14} />;
  if (kind === 'restricted_alternatives') return <ListFilter size={14} />;
  if (EXPRESSION_KINDS.has(kind)) return <PenLine size={14} />;
  return <FileText size={14} />;
}

function riskRing(item: FeedbackItem, color: string) {
  const width = item.risk === 'high' ? 3 : item.risk === 'medium' ? 2 : 1;
  return `0 0 0 ${width}px color-mix(in srgb, ${color} ${item.risk === 'low' ? '45%' : '75%'}, transparent)`;
}

function FeedbackMarker({ item, selected }: { item: FeedbackItem; selected: boolean }) {
  const color = 'var(--color-text-secondary)';
  return (
    <span
      aria-hidden="true"
      className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full border"
      style={{
        borderColor: color,
        color: selected ? '#ffffff' : color,
        backgroundColor: selected ? color : 'var(--color-bg-primary)',
        boxShadow: riskRing(item, color),
      }}
    >
      <MarkerIcon kind={markerKind(item)} />
    </span>
  );
}

export function FeedbackMarkerRail({
  scope,
  documentId,
  editor,
  canvasElement,
}: {
  scope: 'document' | 'body';
  documentId: string;
  editor: Editor;
  canvasElement?: HTMLDivElement | null;
}) {
  const { t } = useTranslation();
  const { snapshot } = useAnalysisPanelState(documentId);
  const selectedFeedbackId = useAnalysisStore((state) => {
    const selection = state.byDocumentId[documentId]?.selection;
    return selection?.kind === 'feedback' ? selection.feedbackId : undefined;
  });
  const selectFeedback = useAnalysisStore((state) => state.selectFeedback);
  const refreshing = useAnalysisStore(
    (state) => state.byDocumentId[documentId]?.refreshing ?? false,
  );
  const openPanel = useWorkspaceStore((state) => state.openPanel);
  const [positionedGroups, setPositionedGroups] = useState<PositionedGroup[]>([]);
  const spacingSignatureRef = useRef('');
  const frameRef = useRef<number | null>(null);
  const subscribe = useCallback((listener: () => void) => {
    editor.on('transaction', listener);
    return () => { editor.off('transaction', listener); };
  }, [editor]);
  const anchors = useSyncExternalStore(subscribe, () => feedbackAnchorsKey.getState(editor.state));

  const groups = useMemo(() => {
    if (!snapshot || !feedbackAnchorsBelongToSnapshot(anchors, documentId, snapshot.id)) return [];
    return groupFeedback(snapshot.feedbackItems, scope, (id) => feedbackBlockIndex(editor.state, id));
  }, [scope, snapshot, editor, anchors, documentId]);

  const measure = useCallback(() => {
    if (scope !== 'body' || !canvasElement) return;
    const proseMirror = editor.view.dom as HTMLElement;
    const blockElements = [...proseMirror.querySelectorAll<HTMLElement>('[data-feedback-block-index]')];
    const viewport = canvasElement.closest<HTMLElement>('[data-slot="scroll-area-viewport"]');
    const viewportRect = viewport?.getBoundingClientRect();
    const scrollAnchor = viewportRect
      ? blockElements.find((element) => {
          const rect = element.getBoundingClientRect();
          return rect.bottom >= viewportRect.top && rect.top <= viewportRect.bottom;
        })
      : undefined;
    const scrollAnchorTop = scrollAnchor?.getBoundingClientRect().top;
    const spacing: FeedbackBlockSpacing[] = [];

    groups.forEach((group) => {
      if (group.blockIndex === undefined) return;
      const element = blockElements.find(
        (block) => Number(block.dataset.feedbackBlockIndex) === group.blockIndex,
      );
      if (!element) return;
      const computed = window.getComputedStyle(element);
      const currentPadding = Number.parseFloat(computed.paddingTop) + Number.parseFloat(computed.paddingBottom);
      const naturalHeight = Math.max(0, element.getBoundingClientRect().height - currentPadding);
      const difference = Math.max(0, feedbackMarkerStackHeight(group.items.length) - naturalHeight);
      const top = Math.floor(difference / 2);
      const bottom = Math.ceil(difference / 2);
      spacing.push({ blockIndex: group.blockIndex, paddingTop: top, paddingBottom: bottom });
    });

    const signature = JSON.stringify(spacing);
    if (signature !== spacingSignatureRef.current) {
      spacingSignatureRef.current = signature;
      setFeedbackBlockSpacing(editor, spacing);
      window.requestAnimationFrame(() => {
        if (viewport && scrollAnchor && scrollAnchorTop !== undefined) {
          viewport.scrollTop += scrollAnchor.getBoundingClientRect().top - scrollAnchorTop;
        }
        measure();
      });
      return;
    }

    const canvasRect = canvasElement.getBoundingClientRect();
    const next = groups.flatMap((group) => {
      const element = blockElements.find(
        (block) => Number(block.dataset.feedbackBlockIndex) === group.blockIndex,
      );
      if (!element) return [];
      const rect = element.getBoundingClientRect();
      const stackHeight = feedbackMarkerStackHeight(group.items.length);
      return [{
        ...group,
        top: rect.top - canvasRect.top
          + Math.max(0, (rect.height - stackHeight) / 2),
      }];
    });
    setPositionedGroups(next);
  }, [canvasElement, editor, groups, scope]);

  const scheduleMeasure = useCallback(() => {
    if (frameRef.current !== null) window.cancelAnimationFrame(frameRef.current);
    frameRef.current = window.requestAnimationFrame(() => {
      frameRef.current = null;
      measure();
    });
  }, [measure]);

  useLayoutEffect(() => {
    if (scope !== 'body') return undefined;
    scheduleMeasure();
    const observer = new ResizeObserver(scheduleMeasure);
    if (canvasElement) observer.observe(canvasElement);
    observer.observe(editor.view.dom);
    editor.on('update', scheduleMeasure);
    window.addEventListener('resize', scheduleMeasure);
    return () => {
      observer.disconnect();
      editor.off('update', scheduleMeasure);
      window.removeEventListener('resize', scheduleMeasure);
      if (frameRef.current !== null) window.cancelAnimationFrame(frameRef.current);
    };
  }, [canvasElement, editor, scheduleMeasure, scope]);

  useLayoutEffect(() => () => {
    if (scope === 'body' && !editor.isDestroyed) {
      setFeedbackBlockSpacing(editor, []);
    }
  }, [editor, scope]);

  const select = (feedbackId: string) => {
    selectFeedback(documentId, feedbackId);
    openPanel(documentId);
  };

  const feedbackLabel = (item: FeedbackItem, kind: MarkerKind) => {
    const category = item.layer === 'cause' && item.cause
      ? t('feedback.layer.cause', {
          cause: t(`feedback.cause.${item.cause}` as TranslationKey),
        })
      : item.layer === 'argument'
        ? t('feedback.layer.argument')
        : item.layer === 'expression'
          ? t('feedback.layer.expression')
          : t('feedback.layer.document');
    const risk = item.risk
      ? t(`feedback.risk.${item.risk}` as TranslationKey)
      : t('feedback.risk.unrated');
    const type = t(`feedback.kind.${kind}` as TranslationKey);
    return t('feedback.item', {
      category,
      type,
      risk,
      finding: item.finding,
    });
  };

  const markerButton = (item: FeedbackItem) => {
    const kind = markerKind(item);
    const selected = selectedFeedbackId === item.id;
    return (
      <button
        key={item.id}
        type="button"
        aria-label={feedbackLabel(item, kind)}
        aria-pressed={selected}
        onClick={() => select(item.id)}
        className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-full transition-[background-color,opacity] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-offset-2 ${
          selected ? 'opacity-100' : 'opacity-55 hover:opacity-100 focus-visible:opacity-100'
        }`}
      >
        <FeedbackMarker item={item} selected={selected} />
      </button>
    );
  };

  const tone = refreshing ? 'grayscale opacity-55' : 'opacity-100';
  if (scope === 'document') {
    const group = groups[0];
    if (!group) return null;
    const items = documentFeedbackItems(group);
    return (
      <TooltipProvider delayDuration={400}>
        <div
          role="group"
          aria-label={t('feedback.rail')}
          className={`document-feedback-toolbar mt-2 flex items-center justify-center gap-1 transition-opacity duration-200 ${tone}`}
        >
          {items.map((item, index) => {
            const cause = item.layer === 'cause' ? item.cause : null;
            const Icon = cause ? CAUSE_ICONS[cause]
              : item.documentKind === 'coherence' ? GitMerge
                : item.documentKind === 'cohesion' ? AlignLeft : FileText;
            const label = cause
              ? t(`feedback.cause.${cause}` as TranslationKey)
              : t(`feedback.kind.${markerKind(item)}` as TranslationKey);
            const selected = selectedFeedbackId === item.id;
            const separate = item.layer === 'cause' && items[index - 1]?.layer === 'document';
            return (
              <Tooltip key={item.id}>
                <TooltipTrigger asChild>
                  <button
                    type="button"
                    aria-label={label}
                    aria-pressed={selected}
                    onClick={() => select(item.id)}
                    className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-md transition-colors enabled:hover:bg-control-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-300 ${separate ? 'ml-2' : ''} ${
                      selected ? 'bg-control-hover text-neutral-900' : 'text-neutral-500 hover:text-neutral-900'
                    }`}
                  >
                    <Icon size={18} aria-hidden="true" />
                  </button>
                </TooltipTrigger>
                <TooltipContent side="bottom" sideOffset={6}>{label}</TooltipContent>
              </Tooltip>
            );
          })}
        </div>
      </TooltipProvider>
    );
  }

  if (positionedGroups.length === 0) return null;

  return (
    <div
      className={`pointer-events-none absolute bottom-0 right-2 top-0 z-10 w-9 transition-[filter,opacity] duration-200 ${tone}`}
      aria-label={t('feedback.rail')}
    >
      {positionedGroups.map((group) => (
        <div
          key={group.key}
          className="pointer-events-auto absolute left-1/2 flex -translate-x-1/2 flex-col items-center"
          style={{ top: group.top, gap: FEEDBACK_MARKER_GAP }}
        >
          {group.items.map((item) => markerButton(item))}
        </div>
      ))}
    </div>
  );
}
