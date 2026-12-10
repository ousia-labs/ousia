import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '../components/ui/dialog';
import type { DocumentBranchListItem, DocumentListItem } from '../types';

interface DeleteDocumentDialogProps {
  document: DocumentListItem | null;
  branch: DocumentBranchListItem | null;
  branchDescendants: number;
  open: boolean;
  deleting: boolean;
  error: string | null;
  onOpenChange: (open: boolean) => void;
  onConfirm: () => void;
}

export function DeleteDocumentDialog({
  document,
  branch,
  branchDescendants,
  open,
  deleting,
  error,
  onOpenChange,
  onConfirm,
}: DeleteDocumentDialogProps) {
  const { t } = useTranslation();
  const cancelButtonRef = useRef<HTMLButtonElement>(null);
  const title = document?.title?.trim() === 'Untitled' ? '' : document?.title?.trim();
  const displayTitle = branch ? branch.label?.trim() || t('sidebar.branchNumber', { number: branch.branchNumber }) : title || (document
    ? t('common.ideaFallback', { number: document.draftNumber })
    : '');

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!deleting) {
          onOpenChange(nextOpen);
        }
      }}
    >
      <DialogContent
        className="w-[calc(100vw-2rem)] gap-0 overflow-hidden rounded-xl border-0 bg-white p-0 shadow-[0_24px_64px_rgba(15,23,42,0.16)] sm:max-w-[30rem] [&_[data-slot=dialog-close]]:right-4 [&_[data-slot=dialog-close]]:top-4"
        overlayClassName="bg-black/15 supports-backdrop-filter:backdrop-blur-none"
        showCloseButton={!deleting}
        onEscapeKeyDown={(event) => {
          if (deleting) event.preventDefault();
        }}
        onInteractOutside={(event) => {
          if (deleting) event.preventDefault();
        }}
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          cancelButtonRef.current?.focus();
        }}
      >
        <div className="border-b px-6 py-5 pr-14" style={{ borderColor: 'var(--color-border)' }}>
          <DialogHeader className="gap-0">
            <DialogTitle className="text-lg" style={{ color: 'var(--color-text-primary)' }}>
              {t(branch ? 'delete.branchTitle' : 'delete.title')}
            </DialogTitle>
          </DialogHeader>
        </div>

        <div className="px-6 py-5">
          <DialogDescription className="text-sm leading-6" style={{ color: 'var(--color-text-secondary)' }}>
            {branch ? t(branchDescendants > 0 ? 'delete.branchSubtreeDescription' : 'delete.branchDescription', { title: displayTitle }) : displayTitle
              ? t('delete.description', { title: displayTitle })
              : t('delete.descriptionUntitled')}
          </DialogDescription>
          {error ? (
            <p aria-live="polite" className="mt-4 text-sm leading-6" style={{ color: '#b42318' }}>
              {error}
            </p>
          ) : null}
        </div>

        <div className="flex justify-end gap-2 border-t px-6 py-4" style={{ borderColor: 'var(--color-border)' }}>
          <Button
            ref={cancelButtonRef}
            type="button"
            variant="outline"
            className="h-9 rounded-lg px-4"
            disabled={deleting}
            onClick={() => onOpenChange(false)}
          >
            {t('common.cancel')}
          </Button>
          <Button
            type="button"
            className="h-9 rounded-lg px-4"
            disabled={deleting || !document}
            onClick={onConfirm}
          >
            {deleting ? t('delete.deleting') : t(branch ? 'delete.branchSubmit' : 'delete.submit')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
