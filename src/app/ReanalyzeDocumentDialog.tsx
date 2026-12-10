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

interface ReanalyzeDocumentDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onConfirm: () => void;
}

export function ReanalyzeDocumentDialog({
  open,
  onOpenChange,
  onConfirm,
}: ReanalyzeDocumentDialogProps) {
  const { t } = useTranslation();
  const cancelButtonRef = useRef<HTMLButtonElement>(null);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className="w-[calc(100vw-2rem)] gap-0 overflow-hidden rounded-xl border-0 bg-white p-0 shadow-[0_24px_64px_rgba(15,23,42,0.16)] sm:max-w-[30rem] [&_[data-slot=dialog-close]]:right-4 [&_[data-slot=dialog-close]]:top-4"
        overlayClassName="bg-black/15 supports-backdrop-filter:backdrop-blur-none"
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          cancelButtonRef.current?.focus();
        }}
      >
        <div className="border-b px-6 py-5 pr-14" style={{ borderColor: 'var(--color-border)' }}>
          <DialogHeader className="gap-0">
            <DialogTitle className="text-lg" style={{ color: 'var(--color-text-primary)' }}>
              {t('reanalyze.title')}
            </DialogTitle>
          </DialogHeader>
        </div>

        <div className="px-6 py-5">
          <DialogDescription className="text-sm leading-6" style={{ color: 'var(--color-text-secondary)' }}>
            {t('reanalyze.description')}
          </DialogDescription>
        </div>

        <div className="flex justify-end gap-2 border-t px-6 py-4" style={{ borderColor: 'var(--color-border)' }}>
          <Button
            ref={cancelButtonRef}
            type="button"
            variant="outline"
            className="h-9 rounded-lg px-4"
            onClick={() => onOpenChange(false)}
          >
            {t('common.cancel')}
          </Button>
          <Button
            type="button"
            className="h-9 rounded-lg px-4"
            onClick={onConfirm}
          >
            {t('reanalyze.submit')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
