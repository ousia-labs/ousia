import type { AppLanguage, InferenceProvenance } from './settings';
import type { ParagraphReference } from './document';

export interface DocumentRevision {
  title: string;
  content: string;
  revision: string;
}

export interface GuidedMessage {
  id: string;
  role: 'user' | 'assistant';
  text: string;
  references: ParagraphReference[];
  snapshotId: string;
  origin: 'analysis_update' | 'conversation_turn';
  timestamp: string;
  provenance: InferenceProvenance | null;
  language: AppLanguage | null;
}

export interface ParagraphEdit {
  kind: 'replace' | 'insert_before' | 'insert_after';
  paragraphId: string;
  expected: string;
  replacement: string;
}

export interface ParagraphMove {
  paragraphId: string;
  expected: string;
  targetParagraphId: string;
  targetExpected: string;
  placement: 'before' | 'after';
}

export type ProposalStatus = 'pending' | 'kept' | 'rejected' | 'superseded' | 'stale' | 'undone';
export type RevisionAction = 'keep' | 'reject' | 'undo';

export interface GuidedProposal {
  id: string;
  messageId: string;
  snapshotId: string;
  before: DocumentRevision;
  after: DocumentRevision;
  edits: ParagraphEdit[];
  moves: ParagraphMove[];
  status: ProposalStatus;
}

export interface GuidedConversation {
  id: string;
  documentId: string;
  snapshotId: string;
  messages: GuidedMessage[];
  proposals: GuidedProposal[];
  revealedMessageIds: string[];
}

export interface GuidedState {
  conversation: GuidedConversation | null;
  document: DocumentRevision;
  canUndo: boolean;
}
