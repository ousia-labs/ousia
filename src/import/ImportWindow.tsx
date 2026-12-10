import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from 'react-i18next';
import { Check, X } from 'lucide-react';
import { setUiLocale, type UiLocale } from '../i18n';
import { Button } from '../components/ui/button';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';
import { importCatalogs } from '../i18n/importCatalogs';

interface ImportState {
  phase: string; error: string | null; language: UiLocale; nativeControls: boolean;
}
export function ImportWindow() {
  const { t } = useTranslation();
  const [state, setState] = useState<ImportState | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [phaseReady, setPhaseReady] = useState(false);
  const locked = useRef(false);
  const phaseRef = useRef('');
  useEffect(() => {
    let disposed = false, polling = false;
    const poll = async () => {
      if (polling || locked.current || phaseRef.current === 'closed') return;
      polling = true;
      const requestedPhase = phaseRef.current;
      try {
        const next = await invoke<ImportState>('article_import_state');
        if (disposed || locked.current || phaseRef.current !== requestedPhase) return;
        setState(next);
        phaseRef.current = next.phase;
        setPhaseReady(true);
        void setUiLocale(next.language);
      } catch (e) {
        if (disposed) return;
        if (String(e) === 'import.closed') { phaseRef.current = 'closed'; setPhaseReady(false); }
        else setError(String(e));
      }
      finally { polling = false; }
    };
    void poll(); const timer = setInterval(() => { void poll(); }, 400);
    return () => { disposed = true; clearInterval(timer); };
  }, []);
  const action = useCallback(async (command: 'article_begin_capture' | 'article_cancel') => {
    if (locked.current) return;
    locked.current = true; phaseRef.current = 'pending'; setPhaseReady(false); setBusy(true); setError(null);
    try {
      await invoke(command);
    }
    catch (e) { setError(String(e)); }
    finally { phaseRef.current = ''; locked.current = false; setBusy(false); }
  }, []);
  const errorKey = error ?? state?.error;
  const errorText = errorKey && t(errorKey in importCatalogs.en ? errorKey as keyof typeof importCatalogs.en : 'import.failed');
  const acceptLabel = t(!state || state.phase === 'loading' ? 'import.loading' :
    busy || ['capturing', 'processing'].includes(state.phase) ? 'import.capturing' : 'import.capture');
  const cancelLabel = t('import.cancel');
  const acceptEnabled = phaseReady && !busy && state?.phase === 'browsing';
  const phase = state?.phase;
  const accept = useCallback(() => {
    // A queued click must not act on a phase that has just been submitted or replaced.
    if (!acceptEnabled || phaseRef.current !== phase) return;
    void action('article_begin_capture');
  }, [acceptEnabled, phase, action]);
  useEffect(() => {
    const onAction = (event: Event) => {
      const intent = (event as CustomEvent).detail;
      if (intent === 'accept') accept();
      if (intent === 'cancel') void action('article_cancel');
    };
    window.addEventListener('ousia-import-action', onAction);
    return () => window.removeEventListener('ousia-import-action', onAction);
  }, [accept, action]);
  useEffect(() => {
    if (!phase) return;
    void invoke('article_toolbar_presentation', { presentation: {
      accept: acceptLabel, cancel: cancelLabel, error: errorText || '',
      acceptEnabled, cancelEnabled: !busy,
    } }).catch(e => setError(String(e)));
  }, [phase, acceptLabel, cancelLabel, errorText, acceptEnabled, busy]);

  if (state?.nativeControls) return null;
  return <div role="toolbar"
    className="fixed inset-x-0 bottom-0 flex flex-col items-center justify-end gap-2 border-t px-6 pb-[18px] text-sm"
    style={{ height: errorText ? 120 : 72, color: 'var(--color-text-primary)',
      background: 'var(--color-bg-secondary)', borderColor: 'var(--color-border)' }}>
    {errorText && <p role="alert" className="max-h-[50px] overflow-auto text-center text-sm text-red-700">{errorText}</p>}
    <TooltipProvider delayDuration={400}>
      <div className="flex justify-center gap-2.5">
        <Tooltip><TooltipTrigger asChild>
          <Button variant="ghost" disabled={busy} aria-label={cancelLabel} className="size-9 rounded-lg p-0"
            onClick={() => { void action('article_cancel'); }}><X className="size-4" aria-hidden="true" /></Button>
        </TooltipTrigger><TooltipContent side="top" sideOffset={6}>{cancelLabel}</TooltipContent></Tooltip>
        <Tooltip><TooltipTrigger asChild>
          <Button disabled={!acceptEnabled} aria-label={acceptLabel} className="size-9 rounded-lg p-0"
            onClick={accept}><Check className="size-4" aria-hidden="true" /></Button>
        </TooltipTrigger><TooltipContent side="top" sideOffset={6}>{acceptLabel}</TooltipContent></Tooltip>
      </div>
    </TooltipProvider>
  </div>;
}
