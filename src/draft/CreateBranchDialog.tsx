import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from '../components/ui/dialog';
import { Input } from '../components/ui/input';

const MAX_BRANCH_LABEL_LENGTH = 80;

interface CreateBranchDialogProps {
  open: boolean;
  creating: boolean;
  error: string | null;
  onOpenChange: (open: boolean) => void;
  onConfirm: (label: string) => void;
}

export function CreateBranchDialog({
  open,
  creating,
  error,
  onOpenChange,
  onConfirm,
}: CreateBranchDialogProps) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);
  const [label, setLabel] = useState('');
  const [submitted, setSubmitted] = useState(false);

  useEffect(() => {
    if (open) {
      setLabel('');
      setSubmitted(false);
    }
  }, [open]);

  const normalizedLabel = label.trim();
  const length = [...normalizedLabel].length;
  const valid = length > 0 && length <= MAX_BRANCH_LABEL_LENGTH;
  const validationError = submitted
    ? length === 0
      ? t('branch.required')
      : length > MAX_BRANCH_LABEL_LENGTH
        ? t('branch.tooLong', { count: MAX_BRANCH_LABEL_LENGTH })
        : null
    : null;

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!creating) {
          if (!nextOpen) {
            setLabel('');
            setSubmitted(false);
          }
          onOpenChange(nextOpen);
        }
      }}
    >
      <DialogContent
        className="w-[calc(100vw-2rem)] gap-0 overflow-hidden rounded-xl border-0 bg-white p-0 shadow-[0_24px_64px_rgba(15,23,42,0.16)] sm:max-w-[30rem] [&_[data-slot=dialog-close]]:right-4 [&_[data-slot=dialog-close]]:top-4"
        overlayClassName="bg-black/15 supports-backdrop-filter:backdrop-blur-none"
        showCloseButton={!creating}
        onEscapeKeyDown={(event) => {
          if (creating) event.preventDefault();
        }}
        onInteractOutside={(event) => {
          if (creating) event.preventDefault();
        }}
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          inputRef.current?.focus();
        }}
      >
        <form
          onSubmit={(event) => {
            event.preventDefault();
            setSubmitted(true);
            if (valid && !creating) onConfirm(normalizedLabel);
          }}
        >
          <div className="border-b px-6 py-5 pr-14" style={{ borderColor: 'var(--color-border)' }}>
            <DialogHeader className="gap-0">
              <DialogTitle className="text-lg" style={{ color: 'var(--color-text-primary)' }}>
                {t('branch.createTitle')}
              </DialogTitle>
            </DialogHeader>
          </div>

          <div className="px-6 py-5">
            <Input
              ref={inputRef}
              value={label}
              disabled={creating}
              aria-label={t('branch.nameLabel')}
              aria-invalid={Boolean(validationError)}
              aria-describedby={validationError ? 'new-branch-label-error' : undefined}
              autoComplete="off"
              placeholder={t('branch.placeholder')}
              className="h-10 rounded-lg bg-white px-3 text-sm"
              onChange={(event) => setLabel(event.target.value)}
            />
            {validationError ? (
              <p
                id="new-branch-label-error"
                aria-live="polite"
                className="mt-2 text-sm leading-5"
                style={{ color: '#b42318' }}
              >
                {validationError}
              </p>
            ) : null}
            {error ? (
              <p aria-live="polite" className="mt-4 text-sm leading-6" style={{ color: '#b42318' }}>
                {error}
              </p>
            ) : null}
          </div>

          <div className="flex justify-end border-t px-6 py-4" style={{ borderColor: 'var(--color-border)' }}>
            <Button
              type="submit"
              className="h-9 rounded-lg px-4"
              disabled={creating}
            >
              {creating ? t('branch.creating') : t('branch.submit')}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
