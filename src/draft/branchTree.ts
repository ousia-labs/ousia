import type { DocumentBranchListItem } from '../types/document';

export function canCreateBranch(branches: DocumentBranchListItem[], sourceId: string): boolean {
  return branches.some(branch => branch.id === sourceId && branch.parentId === null);
}

export function directBranches(branches: DocumentBranchListItem[], rootId: string) {
  return branches.filter(branch => branch.parentId === rootId);
}

export function branchSubtreeIds(branches: DocumentBranchListItem[], branchId: string): string[] {
  if (!branches.some(branch => branch.id === branchId)) return [];
  const ids = new Set([branchId]);
  const pending = [branchId];
  while (pending.length) {
    const parentId = pending.pop();
    for (const branch of branches) {
      if (branch.parentId === parentId && !ids.has(branch.id)) {
        ids.add(branch.id);
        pending.push(branch.id);
      }
    }
  }
  return [...ids];
}
