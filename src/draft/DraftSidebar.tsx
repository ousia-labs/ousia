import { useEffect, useState } from 'react';
import type { DocumentListItem } from '../types';
import {
  PanelLeftClose,
  Plus,
  Settings,
} from 'lucide-react';
import { motion } from 'motion/react';
import { useTranslation } from 'react-i18next';
import { ScrollArea } from '../components/ui/scroll-area';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';
import { IdeaRow } from './SidebarItems';
import { SidebarOrdering } from './SidebarOrdering';
import type { SidebarOrder } from './sidebarOrder';

interface DraftSidebarProps {
  documents: DocumentListItem[];
  onReorder: (order: SidebarOrder) => Promise<void>;
  onRefresh: () => Promise<unknown>;
  orderingBusy?: boolean;
  currentDocumentId: string | null;
  onSelectDocument: (id: string) => void;
  onCreateBranch: (id: string) => void;
  onExportDocument: (id: string) => void;
  onCopyDocument: (id: string) => void;
  onDeleteDocument: (id: string) => void;
  onDeleteBranch: (id: string) => void;
  onNewDocument: () => void;
  onOpenSettings?: () => void;
  onHideSidebar?: () => void;
  isLoading?: boolean;
  error?: string | null;
  onRetry?: () => void;
  documentActionBusy?: boolean;
}

export function DraftSidebar({
  documents,
  onReorder,
  onRefresh,
  orderingBusy = false,
  currentDocumentId,
  onSelectDocument,
  onCreateBranch,
  onExportDocument,
  onCopyDocument,
  onDeleteDocument,
  onDeleteBranch,
  onNewDocument,
  onOpenSettings,
  onHideSidebar,
  isLoading = false,
  error = null,
  onRetry,
  documentActionBusy = false,
}: DraftSidebarProps) {
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const activeIdea = documents.find(idea => idea.branches.some(branch => branch.id === currentDocumentId));
  const activeBranch = activeIdea?.branches.find(branch => branch.id === currentDocumentId);
  const rootId = activeBranch ? activeBranch.parentId ?? activeBranch.id : null;
  const expandableRootId = rootId && activeIdea?.branches.some(branch => branch.parentId === rootId)
    ? rootId : null;

  useEffect(() => {
    if (!expandableRootId) return;
    setExpanded((current) => {
      if (current.has(expandableRootId)) return current;
      const next = new Set(current);
      next.add(expandableRootId);
      return next;
    });
  }, [currentDocumentId, expandableRootId]);

  const toggleExpanded = (id: string) => {
    setExpanded((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id); else next.add(id);
      return next;
    });
  };

  return (
    <aside
      className="flex h-full min-h-0 w-full min-w-0 flex-col"
      style={{ backgroundColor: 'var(--color-bg-primary)' }}
    >
      <div aria-hidden="true" className="shrink-0" style={{ height: 'var(--panel-scroll-top-inset)' }} />
      <div className="draft-sidebar-fade relative h-full min-h-0 flex-1 overflow-hidden">
        <ScrollArea className="draft-sidebar-scroll-area h-full min-h-0 w-full min-w-0">
          <div className="w-full min-w-0 px-3 pb-4">
            {isLoading ? (
              <div className="rounded-2xl px-4 py-5 text-sm leading-6" style={{ color: 'var(--color-text-muted)' }}>
                {t('sidebar.loading')}
              </div>
            ) : error ? (
              <div className="rounded-2xl border px-4 py-5 text-sm leading-6" style={{ borderColor: 'rgba(239, 68, 68, 0.18)', color: '#b91c1c' }}>
                <p>{error}</p>
                {onRetry && (
                  <button
                    type="button"
                    onClick={onRetry}
                    className="mt-4 rounded-xl border px-3 py-2 text-sm font-medium"
                    style={{ borderColor: 'var(--color-border)', color: 'var(--color-text-primary)', backgroundColor: '#ffffff' }}
                  >
                    {t('common.retry')}
                  </button>
                )}
              </div>
            ) : documents.length === 0 ? (
              <div className="rounded-2xl px-4 py-5 text-sm leading-6" style={{ color: 'var(--color-text-muted)' }}>
                {t('sidebar.empty')}
              </div>
            ) : (
              <SidebarOrdering documents={documents} busy={orderingBusy || documentActionBusy}
                onReorder={onReorder} onRefresh={onRefresh}>
                {(ordered) => <ul className="w-full min-w-0 space-y-0.5">
                  {ordered.map((idea, index) => {
                    const root = idea.branches.find(branch => branch.parentId === null);
                    return <IdeaRow key={idea.id} idea={idea} index={index}
                      currentDocumentId={currentDocumentId} isOpen={!!root && expanded.has(root.id)}
                      onToggle={() => { if (root) toggleExpanded(root.id); }}
                      onSelect={onSelectDocument} onCreateBranch={onCreateBranch}
                      onExport={onExportDocument} onCopy={onCopyDocument}
                      onDelete={onDeleteDocument} onDeleteBranch={onDeleteBranch}
                      busy={documentActionBusy} />;
                  })}
                </ul>}
              </SidebarOrdering>
            )}
          </div>
        </ScrollArea>
      </div>

      <TooltipProvider delayDuration={400}>
        <div className="flex shrink-0 justify-center gap-4 px-4 py-4">
          <Tooltip>
            <TooltipTrigger asChild>
              <motion.button
                layoutId="sidebar-settings-button"
                transition={{ duration: 0.46, ease: [0.22, 1, 0.36, 1] }}
                type="button"
                onClick={onOpenSettings}
                aria-label={t('sidebar.settings')}
                className="flex h-11 w-11 items-center justify-center rounded-xl transition-colors enabled:hover:bg-control-hover"
                style={{ color: 'var(--color-text-primary)' }}
              >
                <Settings size={18} />
              </motion.button>
            </TooltipTrigger>
            <TooltipContent side="top" sideOffset={6}>{t('sidebar.settings')}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <motion.button
                layoutId="sidebar-plus-button"
                transition={{ duration: 0.46, ease: [0.22, 1, 0.36, 1] }}
                type="button"
                onClick={onNewDocument}
                aria-label={t('sidebar.newDraft')}
                className="flex h-11 w-11 items-center justify-center rounded-xl transition-colors enabled:hover:bg-control-hover"
                style={{ color: 'var(--color-text-primary)' }}
              >
                <Plus size={18} />
              </motion.button>
            </TooltipTrigger>
            <TooltipContent side="top" sideOffset={6}>{t('sidebar.newDraft')}</TooltipContent>
          </Tooltip>
          {onHideSidebar && (
            <Tooltip>
              <TooltipTrigger asChild>
                <motion.button
                  layoutId="sidebar-toggle-button"
                  transition={{ duration: 0.46, ease: [0.22, 1, 0.36, 1] }}
                  type="button"
                  onClick={onHideSidebar}
                  aria-label={t('sidebar.hide')}
                  className="flex h-11 w-11 items-center justify-center rounded-xl transition-colors enabled:hover:bg-control-hover"
                  style={{ color: 'var(--color-text-primary)' }}
                >
                  <PanelLeftClose size={18} />
                </motion.button>
              </TooltipTrigger>
              <TooltipContent side="top" sideOffset={6}>{t('sidebar.hide')}</TooltipContent>
            </Tooltip>
          )}
        </div>
      </TooltipProvider>
    </aside>
  );
}
