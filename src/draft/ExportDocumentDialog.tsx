import { FileCode2, FileDown, FileText } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '../components/ui/dialog';
import type { ExportFormat } from '../types';
import type { TranslationKey } from '../i18n/catalogs';

const formatChoices: Array<{
  format: ExportFormat;
  labelKey: TranslationKey;
  icon: typeof FileText;
}> = [
  { format: 'pdf', labelKey: 'export.pdf', icon: FileText },
  { format: 'docx', labelKey: 'export.docx', icon: FileDown },
  { format: 'markdown', labelKey: 'export.markdown', icon: FileCode2 },
];

interface ExportDocumentDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSelect: (format: ExportFormat) => void;
}

export function ExportDocumentDialog({
  open,
  onOpenChange,
  onSelect,
}: ExportDocumentDialogProps) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className="w-[calc(100vw-2rem)] gap-0 overflow-hidden rounded-xl border-0 bg-white p-0 shadow-[0_24px_64px_rgba(15,23,42,0.16)] sm:max-w-[26rem] [&_[data-slot=dialog-close]]:right-4 [&_[data-slot=dialog-close]]:top-4"
        overlayClassName="bg-black/15 supports-backdrop-filter:backdrop-blur-none"
      >
        <div className="border-b px-6 py-5 pr-14" style={{ borderColor: 'var(--color-border)' }}>
          <DialogHeader className="gap-0">
            <DialogTitle className="text-lg" style={{ color: 'var(--color-text-primary)' }}>
              {t('export.title')}
            </DialogTitle>
            <DialogDescription className="sr-only">
              {t('export.description')}
            </DialogDescription>
          </DialogHeader>
        </div>

        <div className="space-y-1 p-3">
          {formatChoices.map(({ format, labelKey, icon: Icon }) => (
            <button
              key={format}
              type="button"
              className="flex h-12 w-full items-center gap-3 rounded-lg px-3 text-left text-sm font-medium transition-colors enabled:hover:bg-control-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-300"
              style={{ color: 'var(--color-text-primary)' }}
              onClick={() => onSelect(format)}
            >
              <Icon className="size-4" aria-hidden="true" />
              <span>{t(labelKey)}</span>
            </button>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}

interface ExportErrorDialogProps {
  error: string | null;
  onOpenChange: (open: boolean) => void;
}

export function ExportErrorDialog({ error, onOpenChange }: ExportErrorDialogProps) {
  const { t } = useTranslation();
  return (
    <Dialog open={Boolean(error)} onOpenChange={onOpenChange}>
      <DialogContent
        className="w-[calc(100vw-2rem)] gap-0 overflow-hidden rounded-xl border-0 bg-white p-0 shadow-[0_24px_64px_rgba(15,23,42,0.16)] sm:max-w-[30rem] [&_[data-slot=dialog-close]]:right-4 [&_[data-slot=dialog-close]]:top-4"
        overlayClassName="bg-black/15 supports-backdrop-filter:backdrop-blur-none"
      >
        <div className="border-b px-6 py-5 pr-14" style={{ borderColor: 'var(--color-border)' }}>
          <DialogHeader className="gap-0">
            <DialogTitle className="text-lg" style={{ color: 'var(--color-text-primary)' }}>
              {t('export.failed')}
            </DialogTitle>
          </DialogHeader>
        </div>
        <div className="px-6 py-5">
          <DialogDescription className="text-sm leading-6" style={{ color: 'var(--color-text-secondary)' }}>
            {error}
          </DialogDescription>
        </div>
      </DialogContent>
    </Dialog>
  );
}
