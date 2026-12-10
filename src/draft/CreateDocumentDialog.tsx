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
import { articleUrl } from '../import/article';

const MAX_TITLE_LENGTH = 80;

function characterCount(value: string) {
  return [...value].length;
}

interface CreateDocumentDialogProps {
  open: boolean;
  initialMode?: 'write' | 'import';
  creating: boolean;
  error: string | null;
  onOpenChange: (open: boolean) => void;
  onConfirm: (title: string) => void;
  onImport?: (url: string) => void;
}

export function CreateDocumentDialog({
  open,
  initialMode = 'write',
  creating,
  error,
  onOpenChange,
  onConfirm,
  onImport,
}: CreateDocumentDialogProps) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);
  const [title, setTitle] = useState('');
  const [urlMode, setUrlMode] = useState(false);
  const [url, setUrl] = useState('');
  const canImport = Boolean(onImport);

  useEffect(() => {
    if (open) { setTitle(''); setUrl(''); setUrlMode(initialMode === 'import' && canImport); }
  }, [open, initialMode, canImport]);

  const normalizedTitle = title.trim();
  const length = characterCount(normalizedTitle);
  let validUrl = false;
  try { articleUrl(url); validUrl = true; } catch { /* incomplete input */ }
  const valid = urlMode ? validUrl : length <= MAX_TITLE_LENGTH;
  const lengthError = urlMode
    ? (url.trim() && !validUrl ? t('import.invalidUrl') : null)
    : length > MAX_TITLE_LENGTH ? t('create.tooLong', { count: MAX_TITLE_LENGTH }) : null;

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!creating) onOpenChange(nextOpen);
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
            if (valid && !creating) { if (urlMode) onImport?.(url.trim()); else onConfirm(normalizedTitle); }
          }}
        >
          <div className="border-b px-6 py-5 pr-14" style={{ borderColor: 'var(--color-border)' }}>
            <DialogHeader className="gap-0">
              <DialogTitle className="text-lg" style={{ color: 'var(--color-text-primary)' }}>
                {t(urlMode ? 'import.action' : 'create.title')}
              </DialogTitle>
            </DialogHeader>
          </div>

          <div className="px-6 py-5">
            <Input
              ref={inputRef}
              value={urlMode ? url : title}
              disabled={creating}
              aria-label={t(urlMode ? 'import.url' : 'create.titleLabel')}
              aria-invalid={Boolean(lengthError)}
              aria-describedby={lengthError ? 'new-document-title-error' : undefined}
              autoComplete="off"
              placeholder={urlMode ? 'https://…' : t('create.placeholder')}
              className="h-10 rounded-lg bg-white px-3 text-sm"
              onChange={(event) => urlMode ? setUrl(event.target.value) : setTitle(event.target.value)}
            />
            {lengthError ? (
              <p
                id="new-document-title-error"
                aria-live="polite"
                className="mt-2 text-sm leading-5"
                style={{ color: '#b42318' }}
              >
                {lengthError}
              </p>
            ) : null}
            {error ? (
              <p aria-live="polite" className="mt-4 text-sm leading-6" style={{ color: '#b42318' }}>
                {error}
              </p>
            ) : null}
          </div>

          <div className="flex justify-end gap-2 border-t px-6 py-4" style={{ borderColor: 'var(--color-border)' }}>
            {onImport && <Button type="button" variant="ghost" disabled={creating} className="mr-auto h-9 rounded-lg"
              onClick={() => { setUrlMode(!urlMode); inputRef.current?.focus(); }}>
              {t(urlMode ? 'create.write' : 'import.action')}
            </Button>}
            <Button
              type="submit"
              className="h-9 rounded-lg px-4"
              disabled={creating || !valid}
            >
              {creating ? t(urlMode ? 'import.loading' : 'create.starting') : t(urlMode ? 'import.open' : 'create.submit')}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
