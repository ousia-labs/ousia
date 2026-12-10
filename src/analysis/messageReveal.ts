interface RevealMessage {
  id: string;
  role: 'user' | 'assistant';
}

export interface ConversationRevealPlan {
  animatedMessageId?: string;
  supersededMessageIds: string[];
}

export function conversationRevealPlan(
  messages: readonly RevealMessage[],
  revealedMessageIds: readonly string[],
  activeMessageId?: string,
): ConversationRevealPlan {
  const revealed = new Set(revealedMessageIds);
  const unseenAssistantIds = messages
    .filter((message) => message.role === 'assistant' && !revealed.has(message.id))
    .map((message) => message.id);
  const latestUnseenId = unseenAssistantIds[unseenAssistantIds.length - 1];
  const activeIndex = activeMessageId
    ? messages.findIndex((message) => (
        message.id === activeMessageId && message.role === 'assistant'
      ))
    : -1;
  const latestUnseenIndex = latestUnseenId
    ? messages.findIndex((message) => message.id === latestUnseenId)
    : -1;
  const animatedMessageId = activeIndex >= 0 && latestUnseenIndex <= activeIndex
    ? activeMessageId
    : latestUnseenId;

  return {
    animatedMessageId,
    supersededMessageIds: unseenAssistantIds.filter((id) => id !== animatedMessageId),
  };
}
