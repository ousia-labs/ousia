import type { ReactNode } from 'react';
import { PanelLeftOpen, Plus, Settings } from 'lucide-react';
import { AnimatePresence, LayoutGroup, motion } from 'motion/react';
import { useTranslation } from 'react-i18next';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';

interface AppShellProps {
  contentHeader?: ReactNode;
  sidebar: ReactNode;
  content: ReactNode;
  sidebarHidden?: boolean;
  onShowSidebar?: () => void;
  onNewDocument?: () => void;
  onOpenSettings?: () => void;
}

export function AppShell({
  contentHeader,
  sidebar,
  content,
  sidebarHidden = false,
  onShowSidebar,
  onNewDocument,
  onOpenSettings,
}: AppShellProps) {
  const { t } = useTranslation();
  const expandedSidebarWidth = 320;
  const collapsedSidebarWidth = 88;

  const collapsedSidebar = (
    <TooltipProvider delayDuration={400}>
      <div
        className="sidebar-surface relative h-full min-h-0 min-w-0 overflow-hidden"
        style={{
          backgroundColor: 'var(--color-bg-primary)',
        }}
      >
        <motion.div
          key="sidebar-collapsed"
          initial={{ opacity: 0, x: -10 }}
          animate={{ opacity: 1, x: 0 }}
          exit={{ opacity: 0, x: -10 }}
          transition={{ duration: 0.38, ease: [0.22, 1, 0.36, 1] }}
          className="flex h-full flex-col items-center justify-end gap-3 px-[1px] pb-3"
        >
          <Tooltip>
            <TooltipTrigger asChild>
              <motion.button
                layoutId="sidebar-settings-button"
                transition={{ duration: 0.46, ease: [0.22, 1, 0.36, 1] }}
                type="button"
                onClick={onOpenSettings}
                aria-label={t('sidebar.settings')}
                className="flex h-11 w-11 items-center justify-center rounded-xl transition-colors enabled:hover:bg-control-hover"
                style={{
                  color: 'var(--color-text-primary)',
                }}
              >
                <Settings size={18} />
              </motion.button>
            </TooltipTrigger>
            <TooltipContent side="right" sideOffset={6}>{t('sidebar.settings')}</TooltipContent>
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
                style={{
                  color: 'var(--color-text-primary)',
                }}
              >
                <Plus size={18} className="sidebar-new-document-icon" />
              </motion.button>
            </TooltipTrigger>
            <TooltipContent side="right" sideOffset={6}>{t('sidebar.newDraft')}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <motion.button
                layoutId="sidebar-toggle-button"
                transition={{ duration: 0.46, ease: [0.22, 1, 0.36, 1] }}
                type="button"
                onClick={onShowSidebar}
                aria-label={t('sidebar.show')}
                className="flex h-11 w-11 items-center justify-center rounded-xl transition-colors enabled:hover:bg-control-hover"
                style={{
                  color: 'var(--color-text-primary)',
                }}
              >
                <PanelLeftOpen size={18} />
              </motion.button>
            </TooltipTrigger>
            <TooltipContent side="right" sideOffset={6}>{t('sidebar.show')}</TooltipContent>
          </Tooltip>
        </motion.div>
      </div>
    </TooltipProvider>
  );

  return (
    <div className="flex h-full min-h-0 flex-col">
      {contentHeader ? (
        <div
          className="relative flex h-14 shrink-0 items-center border-b px-4"
          style={{ borderColor: 'var(--color-border)', backgroundColor: 'var(--color-bg-primary)' }}
        >
          <div data-tauri-drag-region className="absolute inset-0" aria-hidden="true" />
          <div className="relative z-10 w-full min-w-0">
            {contentHeader}
          </div>
        </div>
      ) : null}

      <div className="min-h-0 min-w-0 flex-1 overflow-hidden">
        <LayoutGroup id="app-sidebar-controls">
          {sidebarHidden ? (
            <div className="flex h-full min-h-0 min-w-0 overflow-hidden">
              <div className="h-full min-h-0 shrink-0" style={{ width: collapsedSidebarWidth }}>
                {collapsedSidebar}
              </div>
              <motion.div
                layout
                transition={{ duration: 0.42, ease: [0.22, 1, 0.36, 1] }}
                className="min-h-0 min-w-0 flex-1 overflow-hidden"
              >
                {content}
              </motion.div>
            </div>
          ) : (
            <div className="flex h-full min-h-0 min-w-0 overflow-hidden">
              <motion.div
                layout
                transition={{ duration: 0.42, ease: [0.22, 1, 0.36, 1] }}
                className="sidebar-surface min-h-0 shrink-0"
                style={{
                  width: expandedSidebarWidth,
                  backgroundColor: 'var(--color-bg-primary)',
                }}
              >
                <AnimatePresence initial={false}>
                  <motion.div
                    key="sidebar-expanded"
                    initial={{ opacity: 0, x: -14 }}
                    animate={{ opacity: 1, x: 0 }}
                    exit={{ opacity: 0, x: -14 }}
                    transition={{ duration: 0.42, ease: [0.22, 1, 0.36, 1] }}
                    className="h-full min-h-0 min-w-0"
                  >
                    {sidebar}
                  </motion.div>
                </AnimatePresence>
              </motion.div>
              <motion.div
                layout
                transition={{ duration: 0.42, ease: [0.22, 1, 0.36, 1] }}
                className="min-h-0 min-w-0 flex-1 overflow-hidden"
              >
                {content}
              </motion.div>
            </div>
          )}
        </LayoutGroup>
      </div>
    </div>
  );
}
