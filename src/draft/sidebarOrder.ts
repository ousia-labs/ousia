import type { DocumentListItem } from '../types/document';

export interface SidebarOrder {
  ids: string[];
  parentId: string | null;
}

export function scopeIds(documents: DocumentListItem[], parentId: string | null): string[] {
  if (parentId === null) return documents.map(idea => idea.id);
  const idea = documents.find(idea => idea.branches.some(branch => branch.id === parentId && branch.parentId === null));
  return idea?.branches.filter(branch => branch.parentId === parentId).map(branch => branch.id) ?? [];
}

export function movedOrder(documents: DocumentListItem[], id: string, parentId: string | null, index: number): SidebarOrder | null {
  const ids = scopeIds(documents, parentId);
  const from = ids.indexOf(id);
  if (from < 0 || !Number.isInteger(index) || index < 0 || index >= ids.length || from === index) return null;
  ids.splice(from, 1);
  ids.splice(index, 0, id);
  return { ids, parentId };
}

export function applySidebarOrder(documents: DocumentListItem[], order: SidebarOrder): DocumentListItem[] {
  if (order.parentId !== null && !documents.some(idea => idea.branches.some(branch =>
    branch.id === order.parentId && branch.parentId === null))) return documents;
  const existing = scopeIds(documents, order.parentId);
  const requested = new Set(order.ids);
  if (requested.size !== order.ids.length || existing.length !== order.ids.length
    || existing.some(id => !requested.has(id))) return documents;
  if (order.parentId === null) {
    const byId = new Map(documents.map(idea => [idea.id, idea]));
    return order.ids.map(id => byId.get(id)!);
  }
  return documents.map(idea => {
    if (!idea.branches.some(branch => branch.id === order.parentId && branch.parentId === null)) return idea;
    const siblings = new Map(idea.branches.filter(branch => branch.parentId === order.parentId).map(branch => [branch.id, branch]));
    return { ...idea, branches: [
      ...idea.branches.filter(branch => branch.parentId !== order.parentId),
      ...order.ids.map(id => siblings.get(id)!),
    ] };
  });
}

/** Titles, labels, active selection, and content do not invalidate a drag. */
export function sidebarStructure(documents: DocumentListItem[]): string {
  return JSON.stringify(documents.map(idea => [idea.id, idea.branches.map(branch => [branch.id, branch.parentId])]));
}
