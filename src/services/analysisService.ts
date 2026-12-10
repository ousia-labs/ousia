import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AnalysisConversationContext,
  AnalysisConversationState,
  AnalysisProgress,
  AnalysisSnapshot,
  FeedbackItem,
  FeedbackStatus,
} from '../types';
import { invokeCommand } from './tauri';

export const analysisService = {
  async loadSnapshot(documentId: string): Promise<AnalysisSnapshot | null> {
    return invokeCommand<AnalysisSnapshot | null>('load_analysis_snapshot', { documentId });
  },

  async markOverviewRevealed(documentId: string, snapshotId: string): Promise<void> {
    return invokeCommand<void>('mark_analysis_overview_revealed', { documentId, snapshotId });
  },

  async refreshSnapshot(documentId: string, runId: string): Promise<AnalysisSnapshot | null> {
    return invokeCommand<AnalysisSnapshot | null>('refresh_analysis_snapshot', { documentId, runId });
  },

  async cancelAnalysis(documentId: string, runId: string): Promise<boolean> {
    return invokeCommand<boolean>('cancel_analysis', { documentId, runId });
  },

  async listenToProgress(
    onProgress: (progress: AnalysisProgress) => void,
  ): Promise<UnlistenFn> {
    return listen<AnalysisProgress>('analysis-progress', (event) => {
      onProgress(event.payload);
    });
  },

  async setFeedbackStatus(feedbackId: string, status: FeedbackStatus): Promise<FeedbackItem> {
    return invokeCommand<FeedbackItem>('set_feedback_status', { feedbackId, status });
  },

  async loadConversation(
    documentId: string,
    snapshotId: string,
    context: AnalysisConversationContext,
  ): Promise<AnalysisConversationState> {
    return invokeCommand<AnalysisConversationState>('load_analysis_conversation', {
      documentId,
      snapshotId,
      context,
    });
  },

  async continueConversation(
    documentId: string,
    snapshotId: string,
    context: AnalysisConversationContext,
    requestId: string,
    message: string,
  ): Promise<AnalysisConversationState | null> {
    return invokeCommand<AnalysisConversationState | null>('continue_analysis_conversation', {
      documentId,
      snapshotId,
      context,
      requestId,
      message,
    });
  },

  async markConversationMessageRevealed(
    conversationId: string,
    messageId: string,
  ): Promise<void> {
    return invokeCommand<void>('mark_analysis_conversation_message_revealed', {
      conversationId,
      messageId,
    });
  },
};
