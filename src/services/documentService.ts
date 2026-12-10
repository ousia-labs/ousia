import type { BranchCreationResult, BranchDeletionResult, DocumentListItem, ExportFormat } from '../types';
import { invokeCommand } from './tauri';
import type { DocumentRevision } from '../types/guided';

export const documentService = {
  async listDocuments(): Promise<DocumentListItem[]> {
    return invokeCommand<DocumentListItem[]>('list_documents');
  },

  async saveSidebarOrder(ids: string[], parentId: string | null): Promise<void> {
    await invokeCommand('save_sidebar_order', { ids, parentId });
  },

  async createDocument(id: string, title: string): Promise<number> {
    return invokeCommand<number>('create_document', { id, title });
  },

  async createBranch(documentId: string, label: string): Promise<BranchCreationResult> {
    return invokeCommand<BranchCreationResult>('create_document_branch', { documentId, label });
  },

  async renameBranch(documentId: string, label: string): Promise<string> {
    return invokeCommand<string>('rename_document_branch', { documentId, label });
  },

  async selectBranch(documentId: string): Promise<void> {
    await invokeCommand('select_document_branch', { documentId });
  },

  async deleteBranch(documentId: string): Promise<BranchDeletionResult> {
    return invokeCommand<BranchDeletionResult>('delete_document_branch', { documentId });
  },

  async loadRevision(documentId: string): Promise<DocumentRevision> {
    return invokeCommand<DocumentRevision>('load_document_revision', { documentId });
  },

  async saveDraft(documentId: string, content: string, title: string, expectedRevision: string): Promise<string> {
    return invokeCommand<string>('save_draft', { documentId, content, title, expectedRevision });
  },

  async deleteDocument(documentId: string): Promise<void> {
    await invokeCommand('delete_document', { documentId });
  },

  async exportDocument(documentId: string, format: ExportFormat): Promise<boolean> {
    return invokeCommand<boolean>('export_document', { documentId, format });
  },

  async copyDocumentAsMarkdown(documentId: string): Promise<void> {
    await invokeCommand('copy_document_as_markdown', { documentId });
  },
};
