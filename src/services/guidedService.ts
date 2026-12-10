import { invokeCommand } from './tauri';
import type { GuidedState, RevisionAction } from '../types/guided';

export const guidedService = {
  load: (documentId: string) => invokeCommand<GuidedState>('load_guided_revision', { documentId }),
  prepare: (documentId: string, snapshotId: string) =>
    invokeCommand<GuidedState>('prepare_guided_revision', { documentId, snapshotId }),
  turn: (documentId: string, snapshotId: string, requestId: string, message: string) =>
    invokeCommand<GuidedState | null>('continue_guided_revision', { documentId, snapshotId, requestId, message }),
  revise: (documentId: string, proposalId: string, action: RevisionAction) =>
    invokeCommand<GuidedState>('change_guided_revision', { documentId, proposalId, action }),
  reveal: (documentId: string, messageId: string) =>
    invokeCommand<void>('mark_guided_message_revealed', { documentId, messageId }),
};
