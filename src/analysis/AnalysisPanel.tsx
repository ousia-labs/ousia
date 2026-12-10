import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import TextareaAutosize from 'react-textarea-autosize';
import {
  AlertTriangle,
  ArrowUp,
  LoaderCircle,
  RefreshCw,
} from 'lucide-react';
import type { AnalysisConversationContext } from '../types';
import {
  Conversation,
  ConversationContent,
  ConversationScrollButton,
} from '../components/ai/conversation';
import { Message, MessageContent } from '../components/ai/message';
import { TypingText } from '../components/ai/typing-text';
import {
  analysisContextKey,
  feedbackConversationContext,
  useAnalysisStore,
} from '../stores/analysisStore';
import { useAnalysisPanelState } from './useAnalysisPanelState';
import { conversationRevealPlan } from './messageReveal';
import type { TranslationKey } from '../i18n/catalogs';
import { useConversationRunStore } from '../stores/conversationRunStore';
import { useDocumentStore } from '../stores/documentStore';
import { PendingAgentControl } from '../app/PendingAgentControl';
import { AnalysisOverview } from './AnalysisOverview';

export function EmptyAnalysis({
  loading,
  refreshing,
  error,
  onRetry,
}: {
  loading: boolean;
  refreshing: boolean;
  error: string | null;
  onRetry: () => void;
}) {
  const { t } = useTranslation();
  if (!error && (!loading || refreshing)) return null;

  return (
    <div className="h-full min-w-0 overflow-y-auto px-5 py-4 text-sm">
      {error ? (
        <>
          <div role="alert" className="flex items-start gap-2 border-l-2 pl-3 leading-6" style={{ borderColor: '#dc2626', color: '#991b1b' }}>
            <AlertTriangle size={15} className="mt-1 shrink-0" aria-hidden="true" />
            <p className="min-w-0 break-words [overflow-wrap:anywhere]">{error}</p>
          </div>
          <button type="button" onClick={onRetry} disabled={loading || refreshing}
            className="mt-4 inline-flex h-8 items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium disabled:opacity-50"
            style={{ borderColor: 'var(--color-border)' }}>
            <RefreshCw size={14} aria-hidden="true" /> {t('common.retry')}
          </button>
        </>
      ) : (
        <p role="status" className="flex items-center gap-2" style={{ color: 'var(--color-text-muted)' }}>
          <LoaderCircle size={15} className="animate-spin" aria-hidden="true" />
          {t('analysis.checkingExisting')}
        </p>
      )}
    </div>
  );
}

export function AnalysisComposer({
  value,
  disabled,
  busy,
  onChange,
  onSubmit,
}: {
  value: string;
  disabled: boolean;
  busy: boolean;
  onChange: (value: string) => void;
  onSubmit: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="shrink-0 px-5 pb-4 pt-2">
      <div className="relative overflow-hidden rounded-lg border bg-white focus-within:border-[var(--color-border-strong)]" style={{ borderColor: 'var(--color-border)' }}>
        <TextareaAutosize
          value={value}
          disabled={disabled}
          minRows={1}
          maxRows={6}
          cacheMeasurements
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === 'Enter' && !event.shiftKey) {
              event.preventDefault();
              onSubmit();
            }
          }}
          placeholder={t('conversation.placeholder')}
          className="block min-h-12 w-full resize-none overflow-y-auto border-0 bg-transparent py-2.5 pl-3 pr-11 text-sm leading-6 outline-none disabled:opacity-50"
          style={{ color: 'var(--color-text-primary)' }}
        />
        <button
          type="button"
          aria-label={t('analysis.send')}
          disabled={disabled || busy || !value.trim()}
          onClick={onSubmit}
          className="absolute bottom-2 right-2 flex h-7 w-7 items-center justify-center rounded-md disabled:opacity-35"
          style={{ backgroundColor: 'var(--color-text-primary)', color: 'var(--color-bg-primary)' }}
        >
          <ArrowUp size={14} aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}

function AnalysisConversationSurface({
  documentId,
  snapshot,
  context,
  readOnly,
  error,
}: {
  documentId: string;
  snapshot: NonNullable<ReturnType<typeof useAnalysisPanelState>['snapshot']>;
  context: AnalysisConversationContext;
  readOnly: boolean;
  error: string | null;
}) {
  const { t, i18n } = useTranslation();
  const documentState = useAnalysisStore((state) => state.byDocumentId[documentId]);
  const setDraftInput = useAnalysisStore((state) => state.setDraftInput);
  const loadConversation = useAnalysisStore((state) => state.loadConversation);
  const continueConversation = useAnalysisStore((state) => state.continueConversation);
  const cancelConversation = useAnalysisStore((state) => state.cancelConversation);
  const markConversationMessageRevealed = useAnalysisStore(
    (state) => state.markConversationMessageRevealed,
  );
  const revealParagraphReference = useDocumentStore((state) => state.revealParagraphReference);
  const contextKey = analysisContextKey(context);
  const activeConversationRun = useConversationRunStore(
    (state) => state.activeByDocumentId[documentId],
  );
  const conversation = documentState?.conversationByContext[contextKey];
  const conversationLoading = documentState?.conversationLoadingByContext[contextKey] ?? false;
  const conversationRun = documentState?.conversationRunByContext[contextKey];
  const conversationBusy = Boolean(conversationRun);
  const anotherConversationBusy = Boolean(activeConversationRun)
    && (activeConversationRun.kind !== 'feedback' || activeConversationRun.contextKey !== contextKey);
  const conversationError = documentState?.conversationErrorByContext[contextKey];
  const conversationErrorCopy = conversationError && i18n.exists(conversationError)
    ? t(conversationError as TranslationKey)
    : conversationError;
  const draftInput = documentState?.draftInputByContext[contextKey] ?? '';
  const latestMessageId = conversation?.messages[conversation.messages.length - 1]?.id;
  const [activeReveal, setActiveReveal] = useState<{
    conversationId: string;
    messageId: string;
  } | null>(null);
  const revealPlan = useMemo(() => conversationRevealPlan(
    conversation?.messages ?? [],
    conversation?.revealedMessageIds ?? [],
    activeReveal && conversation && activeReveal.conversationId === conversation.id
      ? activeReveal.messageId
      : undefined,
  ), [activeReveal, conversation?.id, conversation?.messages, conversation?.revealedMessageIds]);

  useEffect(() => {
    void loadConversation(documentId, snapshot.id, context);
  }, [context, documentId, loadConversation, snapshot.id]);

  useEffect(() => {
    if (!conversation) return;
    for (const messageId of revealPlan.supersededMessageIds) {
      void markConversationMessageRevealed(
        documentId,
        contextKey,
        conversation.id,
        messageId,
      );
    }
  }, [
    contextKey,
    conversation,
    documentId,
    markConversationMessageRevealed,
    revealPlan.supersededMessageIds,
  ]);

  const submit = () => {
    const message = draftInput.trim();
    if (!message || readOnly || conversationBusy || anotherConversationBusy) return;
    void continueConversation(documentId, snapshot.id, context, message);
  };

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden" style={{ backgroundColor: 'var(--color-bg-primary)' }}>
      <Conversation key={contextKey} className="h-0 min-h-0 min-w-0 flex-1">
        <ConversationContent
          className={`min-w-0 gap-5 px-5 py-4 transition-opacity duration-200 ${
            readOnly ? 'opacity-60' : 'opacity-100'
          }`}
          followKey={latestMessageId ? `${contextKey}:${latestMessageId}` : contextKey}
          scrollClassName="h-full min-h-0 min-w-0"
        >
            {error || conversationError ? (
              <div className="border-l-2 pl-3 text-sm leading-6" style={{ borderColor: '#dc2626', color: '#991b1b' }}>{conversationErrorCopy ?? error}</div>
            ) : null}

            {conversationLoading ? (
              <div className="flex items-center gap-2 text-sm" style={{ color: 'var(--color-text-muted)' }}><LoaderCircle size={15} className="animate-spin" /> {t('analysis.loadingConversation')}</div>
            ) : conversation?.messages.length ? conversation.messages.map((message) => (
              <Message from={message.role} key={message.id} className="min-w-0">
                <MessageContent className={message.role === 'assistant' ? 'w-full max-w-full' : ''}>
                  {message.role === 'assistant' ? (
                    <div className="min-w-0">
                      {message.origin === 'analysis_update' || message.origin === 'analysis_unchanged' ? (
                        <div className="mb-2 text-xs font-medium" style={{ color: 'var(--color-text-muted)' }}>
                          {t('analysis.update')}
                        </div>
                      ) : null}
                      {message.sourceExcerpt ? (
                        <blockquote
                          className="mb-4 ml-4 whitespace-pre-wrap italic leading-6"
                          style={{ color: 'var(--color-text-muted)' }}
                        >
                          &ldquo;{message.sourceExcerpt}&rdquo;
                        </blockquote>
                      ) : null}
                      <TypingText
                        text={message.text}
                        animate={revealPlan.animatedMessageId === message.id}
                        paragraphReferences={message.references}
                        onParagraphReference={(reference) => {
                          revealParagraphReference(documentId, reference);
                        }}
                        onStart={() => {
                          setActiveReveal({
                            conversationId: conversation.id,
                            messageId: message.id,
                          });
                          void markConversationMessageRevealed(
                            documentId,
                            contextKey,
                            conversation.id,
                            message.id,
                          );
                        }}
                        onComplete={() => {
                          setActiveReveal((current) => (
                            current?.conversationId === conversation.id
                              && current.messageId === message.id
                              ? null
                              : current
                          ));
                        }}
                      />
                    </div>
                  ) : <p className="break-words whitespace-pre-wrap leading-6 [overflow-wrap:anywhere]">{message.text}</p>}
                </MessageContent>
              </Message>
            )) : null}

            {conversationBusy ? (
              <Message from="assistant">
                <MessageContent>
                  <PendingAgentControl
                    cancelling={conversationRun?.cancelling ?? false}
                    onCancel={() => { void cancelConversation(documentId, contextKey); }}
                  />
                </MessageContent>
              </Message>
            ) : null}
        </ConversationContent>
        <ConversationScrollButton />
      </Conversation>

      {!readOnly ? (
        <AnalysisComposer
          value={draftInput}
          disabled={conversationLoading || anotherConversationBusy}
          busy={conversationBusy}
          onChange={(value) => setDraftInput(documentId, contextKey, value)}
          onSubmit={submit}
        />
      ) : null}
    </div>
  );
}

export function AnalysisPanel({
  documentId,
}: {
  documentId: string;
}) {
  const { t } = useTranslation();
  const {
    error,
    loadSnapshot,
    loading,
    refreshing,
    snapshot,
    selection,
  } = useAnalysisPanelState(documentId);
  const activeFeedback = useMemo(() => [...(snapshot?.feedbackItems ?? [])]
    .filter((item) => item.status === 'active')
    .sort((left, right) => left.rank - right.rank), [snapshot]);
  const selectedFeedback = selection?.kind === 'feedback'
    ? activeFeedback.find((item) => item.id === selection.feedbackId) : undefined;
  const feedbackContext = useMemo<AnalysisConversationContext | null>(() => selectedFeedback
    ? feedbackConversationContext(selectedFeedback)
    : null, [selectedFeedback]);

  if (!snapshot) {
    return (
      <div className="flex h-full min-h-0 flex-col">
        <div className="min-h-0 flex-1">
          <EmptyAnalysis
            loading={loading}
            refreshing={refreshing}
            error={error}
            onRetry={() => { void loadSnapshot(); }}
          />
        </div>
      </div>
    );
  }

  if (selection?.kind === 'overview' && snapshot.overview) {
    return (
      <div
        className={`h-full overflow-y-auto px-5 py-4 transition-opacity duration-200 ${
          refreshing ? 'opacity-60' : 'opacity-100'
        }`}
        aria-label={t('analysis.overview')}
      >
        {error ? <p role="alert" className="mb-4 text-sm text-red-700">{error}</p> : null}
        <Message from="assistant" className="min-w-0">
          <MessageContent className="w-full max-w-full">
            <AnalysisOverview key={snapshot.id} snapshot={snapshot} />
          </MessageContent>
        </Message>
      </div>
    );
  }

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden" style={{ backgroundColor: 'var(--color-bg-primary)' }}>
      <div className="relative min-h-0 min-w-0 flex-1">
        {selectedFeedback && feedbackContext ? (
          <AnalysisConversationSurface
            documentId={documentId}
            snapshot={snapshot}
            context={feedbackContext}
            readOnly={refreshing}
            error={error}
          />
        ) : (
          <div
            className={`flex h-full items-center justify-center px-8 text-center text-sm transition-opacity duration-200 ${
              refreshing ? 'opacity-60' : 'opacity-100'
            }`}
            style={{ color: 'var(--color-text-muted)' }}
          >
            {error || t(activeFeedback.length ? 'analysis.selectFeedback' : 'analysis.noActiveFeedback')}
          </div>
        )}
      </div>
    </div>
  );
}
