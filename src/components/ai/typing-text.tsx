import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
} from 'react';
import type { Components } from 'streamdown';
import { cn } from '@/lib/utils';
import { paragraphReferenceMarkup } from '@/draft/paragraphReferences';
import type { ParagraphReference } from '@/types';
import { MessageResponse } from './message';

const MIN_REVEAL_MS = 500;
const MAX_REVEAL_MS = 2_200;
const REVEAL_GROWTH_MS = 30;
const REFERENCE_TAGS = { 'ousia-ref': ['dataId'] };
const LITERAL_REFERENCE_TAGS = ['ousia-ref'];

function revealDuration(characterCount: number): number {
  return Math.min(
    MAX_REVEAL_MS,
    MIN_REVEAL_MS + REVEAL_GROWTH_MS * Math.sqrt(characterCount),
  );
}

export function TypingText({
  text,
  animate,
  className,
  onStart,
  onComplete,
  paragraphReferences = [],
  onParagraphReference,
}: {
  text: string;
  animate: boolean;
  className?: string;
  onStart?: () => void;
  onComplete?: () => void;
  paragraphReferences?: readonly ParagraphReference[];
  onParagraphReference?: (reference: ParagraphReference) => void;
}) {
  const characters = useMemo(() => Array.from(text), [text]);
  const [visibleLength, setVisibleLength] = useState(animate ? 0 : characters.length);
  const visibleLengthRef = useRef(animate ? 0 : characters.length);
  const onStartRef = useRef(onStart);
  const onCompleteRef = useRef(onComplete);
  const startedRef = useRef(false);
  const completedRef = useRef(false);

  useEffect(() => {
    onStartRef.current = onStart;
    onCompleteRef.current = onComplete;
  }, [onComplete, onStart]);

  useEffect(() => {
    const showThrough = (length: number) => {
      visibleLengthRef.current = length;
      setVisibleLength(length);
    };

    const complete = () => {
      if (completedRef.current) return;
      completedRef.current = true;
      showThrough(characters.length);
      onCompleteRef.current?.();
    };

    if (!animate) {
      if (startedRef.current) {
        complete();
      } else {
        showThrough(characters.length);
      }
      return;
    }

    if (!startedRef.current) {
      startedRef.current = true;
      showThrough(0);
      onStartRef.current?.();
    }
    if (completedRef.current) return;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      complete();
      return;
    }

    const startLength = Math.min(visibleLengthRef.current, characters.length);
    const remainingLength = characters.length - startLength;
    if (remainingLength === 0) {
      complete();
      return;
    }

    const duration = Math.max(
      16,
      revealDuration(characters.length) * (remainingLength / characters.length),
    );
    const startedAt = performance.now();
    let frameId = 0;

    const revealFrame = (now: number) => {
      const progress = Math.min(1, (now - startedAt) / duration);
      showThrough(Math.min(
        characters.length,
        startLength + Math.ceil(remainingLength * progress),
      ));
      if (progress < 1) {
        frameId = window.requestAnimationFrame(revealFrame);
      } else {
        complete();
      }
    };

    frameId = window.requestAnimationFrame(revealFrame);

    return () => window.cancelAnimationFrame(frameId);
  }, [animate, characters]);

  const isTyping = visibleLength < characters.length;
  const visibleText = characters.slice(0, visibleLength).join('');
  const referencesById = useMemo(() => new Map(
    paragraphReferences.map((reference) => [reference.id, reference]),
  ), [paragraphReferences]);
  const renderedText = useMemo(
    () => paragraphReferenceMarkup(visibleText, paragraphReferences),
    [paragraphReferences, visibleText],
  );
  const referenceComponents = useMemo<Components>(() => ({
    'ousia-ref': ({ children, node: _node, ...props }) => {
      const id = typeof props['data-id'] === 'string' ? props['data-id'] : undefined;
      return id && referencesById.has(id) ? (
        <a
          href="#editor-scroll-container"
          data-paragraph-reference={id}
          aria-disabled={isTyping || undefined}
          tabIndex={isTyping ? -1 : undefined}
          className="paragraph-reference-link"
        >
          {children as ReactNode}
        </a>
      ) : <>{children as ReactNode}</>;
    },
  }), [isTyping, referencesById]);
  const handleReferenceClick = (event: MouseEvent<HTMLDivElement>) => {
    const element = event.target instanceof Element
      ? event.target.closest<HTMLAnchorElement>('a[data-paragraph-reference]')
      : null;
    const id = element?.dataset.paragraphReference;
    if (!id) return;
    event.preventDefault();
    event.stopPropagation();
    if (isTyping) return;
    const reference = referencesById.get(id);
    if (!reference) return;
    onParagraphReference?.(reference);
  };

  return (
    <div className={cn('min-w-0', className)}>
      {isTyping ? <span className="sr-only">{text}</span> : null}
      <div aria-hidden={isTyping || undefined} onClickCapture={handleReferenceClick}>
        <MessageResponse
          className={isTyping ? 'typing-message-response' : undefined}
          allowedTags={REFERENCE_TAGS}
          literalTagContent={LITERAL_REFERENCE_TAGS}
          components={referenceComponents}
        >
          {renderedText}
        </MessageResponse>
      </div>
    </div>
  );
}
