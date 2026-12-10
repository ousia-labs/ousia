import { Fragment, useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AnalysisComposer, EmptyAnalysis } from '../analysis/AnalysisPanel';
import { useAnalysisPanelState } from '../analysis/useAnalysisPanelState';
import { conversationRevealPlan } from '../analysis/messageReveal';
import { Conversation, ConversationContent, ConversationScrollButton } from '../components/ai/conversation';
import { Message, MessageContent } from '../components/ai/message';
import { TypingText } from '../components/ai/typing-text';
import { useGuidedStore } from '../stores/guidedStore';
import { useDocumentStore } from '../stores/documentStore';
import { useConversationRunStore } from '../stores/conversationRunStore';
import { PendingAgentControl } from '../app/PendingAgentControl';
import { GuidedError } from './GuidedError';

export function GuidedPanel({ documentId }: { documentId: string }) {
  const { t } = useTranslation();
  const analysis = useAnalysisPanelState(documentId);
  const savedVersion = useDocumentStore((state) => state.savedDraftVersion);
  const entry = useGuidedStore((state) => state.byDocumentId[documentId]);
  const activeConversationRun = useConversationRunStore(
    (state) => state.activeByDocumentId[documentId],
  );
  const load = useGuidedStore((state) => state.load);
  const reveal = useGuidedStore((state) => state.reveal);
  const conversation = entry?.state?.conversation;
  const [activeReveal, setActiveReveal] = useState<string>();
  const plan = useMemo(() => conversationRevealPlan(conversation?.messages ?? [],
    conversation?.revealedMessageIds ?? [], activeReveal), [conversation, activeReveal]);
  const currentEpoch = conversation?.snapshotId === analysis.snapshot?.id;
  const opened = currentEpoch && conversation?.messages.some((m) => m.snapshotId === conversation.snapshotId && m.role === 'assistant');
  const busy = Boolean(entry?.runId);
  const anotherConversationBusy = Boolean(activeConversationRun)
    && (activeConversationRun.kind !== 'guided' || activeConversationRun.requestId !== entry?.runId);
  const disabled = busy || anotherConversationBusy || Boolean(entry?.changing) || !currentEpoch;
  const revealParagraphReference = useDocumentStore((state) => state.revealParagraphReference);

  useEffect(() => { void load(documentId); }, [documentId, load, savedVersion, analysis.snapshot?.id]);
  useEffect(() => {
    for (const id of plan.supersededMessageIds) void reveal(documentId, id);
  }, [documentId, plan.supersededMessageIds, reveal]);

  if (!analysis.snapshot && !conversation) return <EmptyAnalysis loading={analysis.loading}
    refreshing={analysis.refreshing} error={analysis.error} onRetry={() => { void analysis.loadSnapshot(); }} />;

  const latestId = conversation?.messages[conversation.messages.length - 1]?.id ?? 'empty';
  return <div className="flex h-full min-h-0 min-w-0 flex-col overflow-hidden" aria-label={t('settings.modeGuided')}>
    <Conversation className="h-0 min-h-0 min-w-0 flex-1">
      <ConversationContent className={`min-w-0 gap-5 px-5 py-4 transition-opacity duration-200 ${
        analysis.refreshing ? 'opacity-60' : 'opacity-100'
      }`} scrollClassName="h-full min-h-0 min-w-0"
        followKey={`${latestId}:${entry?.pendingInput ?? ''}:${busy}`}>
        <GuidedError error={entry?.error ?? analysis.error} />
        {entry?.loading && !conversation ? <p className="text-sm text-neutral-500">{t('analysis.loadingConversation')}</p> : null}
        {conversation?.messages.map((message, index) => <Fragment key={message.id}>
          {(index > 0 && message.snapshotId !== conversation.messages[index - 1].snapshotId) ?
            <div className="flex items-center gap-3 text-xs text-neutral-500">
              <span className="min-w-0">{t('guided.epoch')}</span>
              <span className="h-px flex-1 bg-neutral-200" />
            </div> : null}
          <Message from={message.role} className="min-w-0">
            <MessageContent className={message.role === 'assistant' ? 'w-full max-w-full' : ''}>
              {message.role === 'assistant' ? <TypingText text={message.text} animate={plan.animatedMessageId === message.id}
                paragraphReferences={message.references}
                onParagraphReference={(reference) => { revealParagraphReference(documentId, reference); }}
                onStart={() => { setActiveReveal(message.id); void reveal(documentId, message.id); }}
                onComplete={() => setActiveReveal((current) => current === message.id ? undefined : current)} />
                : <p className="whitespace-pre-wrap break-words leading-6 [overflow-wrap:anywhere]">{message.text}</p>}
            </MessageContent>
          </Message>
        </Fragment>)}
        {entry?.pendingInput ? <Message from="user"><MessageContent>
          <p className="whitespace-pre-wrap break-words leading-6 [overflow-wrap:anywhere]">{entry.pendingInput}</p>
        </MessageContent></Message> : null}
        {busy ? <PendingAgentControl
          cancelling={entry?.cancelling ?? false}
          onCancel={() => { void useGuidedStore.getState().cancel(documentId).catch(() => {}); }}
        /> : null}
        {!busy && !analysis.refreshing && !opened && !entry?.loading ?
          <div className="text-sm leading-6 text-neutral-500">
            <p>{t(currentEpoch ? 'guided.openingPending' : 'guided.notStarted')}</p>
          </div> : null}
      </ConversationContent>
      <ConversationScrollButton />
    </Conversation>
    {currentEpoch && !analysis.refreshing ? <AnalysisComposer value={entry?.input ?? ''} disabled={disabled} busy={busy}
      onChange={(input) => useGuidedStore.getState().setInput(documentId, input)}
      onSubmit={() => {
        if (!disabled && analysis.snapshot) void useGuidedStore.getState().send(documentId, analysis.snapshot.id);
      }} /> : null}
  </div>;
}
