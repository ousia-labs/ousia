import type { WorkingMode } from './settings';

export interface DocumentBranchListItem {
  id: string;
  parentId: string | null;
  branchNumber: number;
  label: string | null;
  title: string;
  workingMode: WorkingMode;
}

export interface DocumentListItem {
  id: string;
  title: string;
  draftNumber: number;
  activeBranchId: string;
  branches: DocumentBranchListItem[];
}

export interface BranchCreationResult {
  ideaId: string;
  branchId: string;
}

export interface BranchDeletionResult {
  ideaId: string;
  deletedBranchIds: string[];
  activeBranchId: string;
}

export interface ParagraphReferenceTarget {
  paragraphId: string;
  paragraphIndex: number;
  text: string;
}

export interface ParagraphReference {
  id: string;
  documentRevision: string;
  targets: ParagraphReferenceTarget[];
}

export type ExportFormat = 'pdf' | 'docx' | 'markdown';
