import { ChevronRight, Copy, Download, Ellipsis, GitBranch, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { DocumentBranchListItem, DocumentListItem } from '../types/document';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '../components/ui/dropdown-menu';
import { directBranches } from './branchTree';
import { useOrderMenu, useSortableRow } from './SidebarOrdering';

interface Actions {
  busy: boolean;
  onExport: (id: string) => void;
  onCopy: (id: string) => void;
  onDelete: (id: string) => void;
}

function IdeaActions({ documentId, label, busy, onCreateBranch, onExport, onCopy, onDelete }: Actions & {
  documentId: string;
  label: string;
  onCreateBranch?: (id: string) => void;
}) {
  const { t } = useTranslation();
  const { setMenuOpen } = useOrderMenu();
  return (
    <DropdownMenu onOpenChange={setMenuOpen}>
      <DropdownMenuTrigger asChild>
        <button data-no-drag type="button" aria-label={t('sidebar.actions', { title: label })}
          className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md opacity-0 transition-opacity enabled:hover:bg-black/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-300 group-focus-within:opacity-100 group-hover:opacity-100 data-[state=open]:opacity-100">
          <Ellipsis size={16} aria-hidden="true" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-44">
        {onCreateBranch ? <DropdownMenuItem disabled={busy} onSelect={() => onCreateBranch(documentId)}>
          <GitBranch aria-hidden="true" />{t('sidebar.newBranch')}
        </DropdownMenuItem> : null}
        <DropdownMenuItem disabled={busy} onSelect={() => onExport(documentId)}>
          <Download aria-hidden="true" />{t('sidebar.exportAction')}
        </DropdownMenuItem>
        <DropdownMenuItem disabled={busy} onSelect={() => onCopy(documentId)}>
          <Copy aria-hidden="true" />{t('sidebar.copyAction')}
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem disabled={busy} onSelect={() => onDelete(documentId)}>
          <Trash2 aria-hidden="true" />{t('sidebar.deleteAction')}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function BranchRow({ branch, index, currentDocumentId, onSelect, ...actions }: Actions & {
  branch: DocumentBranchListItem;
  index: number;
  currentDocumentId: string | null;
  onSelect: (id: string) => void;
}) {
  const { t } = useTranslation();
  const label = branch.label?.trim() || t('sidebar.branchNumber', { number: branch.branchNumber });
  const { ref, handleRef } = useSortableRow(branch.id, index, branch.parentId, label);
  const active = branch.id === currentDocumentId;
  return (
    <li ref={ref} data-sort-item={branch.id} className="list-none">
      <div data-sort-row={branch.id}
        className="draft-sidebar-item group flex h-9 min-w-0 items-center gap-1.5 rounded-lg pr-1.5 transition-colors"
        style={{ marginLeft: '20px', backgroundColor: active ? 'rgba(15, 23, 42, 0.11)' : 'transparent',
          color: active ? 'var(--color-text-primary)' : 'var(--color-text-secondary)' }}>
        <span aria-hidden="true" className="h-7 w-7 shrink-0" />
        <button ref={handleRef} data-sort-label type="button" onClick={() => onSelect(branch.id)}
          aria-current={active ? 'page' : undefined}
          className="flex h-full min-w-0 flex-1 items-center overflow-hidden text-left text-xs font-medium">
          <span className="truncate">{label}</span>
        </button>
        <IdeaActions documentId={branch.id} label={label} {...actions} />
      </div>
    </li>
  );
}

export function IdeaRow({ idea, index, currentDocumentId, isOpen, onToggle, onSelect, onCreateBranch, onDeleteBranch, ...actions }: Actions & {
  idea: DocumentListItem;
  index: number;
  currentDocumentId: string | null;
  isOpen: boolean;
  onToggle: () => void;
  onSelect: (id: string) => void;
  onCreateBranch: (id: string) => void;
  onDeleteBranch: (id: string) => void;
}) {
  const { t } = useTranslation();
  const title = idea.title.trim() === 'Untitled' ? '' : idea.title.trim();
  const displayTitle = title || t('common.ideaFallback', { number: idea.draftNumber });
  const { ref, handleRef, targetRef } = useSortableRow(idea.id, index, null, displayTitle);
  const root = idea.branches.find(branch => branch.parentId === null);
  if (!root) return null;
  const branches = directBranches(idea.branches, root.id);
  const isActiveIdea = idea.branches.some(branch => branch.id === currentDocumentId);
  const isRootActive = root.id === currentDocumentId;
  const open = isOpen && branches.length > 0;
  return (
    <li ref={ref} data-sort-item={idea.id} className="w-full min-w-0 list-none">
      <div ref={targetRef} data-sort-row={idea.id}
        className="draft-sidebar-item group flex h-10 w-full min-w-0 items-center gap-1 overflow-hidden rounded-xl px-1.5 transition-colors"
        style={{ backgroundColor: isRootActive ? 'rgba(15, 23, 42, 0.12)' : 'transparent',
          color: isActiveIdea ? 'var(--color-text-primary)' : 'var(--color-text-secondary)' }}>
        <button data-no-drag type="button" disabled={!branches.length} onClick={onToggle}
          aria-label={open ? t('sidebar.collapseBranches') : t('sidebar.expandBranches')} aria-expanded={open}
          className={`flex h-7 w-7 shrink-0 items-center justify-center rounded-md transition-colors ${branches.length ? 'enabled:hover:bg-control-hover' : 'invisible'}`}>
          <ChevronRight size={15} className={`transition-transform ${open ? 'rotate-90' : ''}`} />
        </button>
        <button ref={handleRef} data-sort-label type="button" onClick={() => onSelect(root.id)}
          aria-current={isRootActive ? 'page' : undefined} aria-label={t('sidebar.open', { title: displayTitle })}
          className="flex h-full min-w-0 flex-1 items-center overflow-hidden text-left">
          <span className={`truncate text-sm ${title ? 'font-medium' : 'font-normal'}`}
            style={{ color: title ? 'var(--color-text-primary)' : 'var(--color-text-muted)' }}>{displayTitle}</span>
        </button>
        <IdeaActions documentId={root.id} label={displayTitle} onCreateBranch={onCreateBranch} {...actions} />
      </div>
      {open ? <ul className="pb-1">{branches.map((branch, index) => <BranchRow key={branch.id}
        branch={branch} index={index} currentDocumentId={currentDocumentId} onSelect={onSelect}
        {...actions} onDelete={onDeleteBranch} />)}</ul> : null}
    </li>
  );
}
