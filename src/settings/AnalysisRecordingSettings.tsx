import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CircleDot, FolderOpen, LoaderCircle, X } from 'lucide-react';
import { Button } from '../components/ui/button';
import {
  analysisRecordingService,
  type AnalysisRecordingStatus,
} from '../services/analysisRecordingService';

export function AnalysisRecordingSettings() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<AnalysisRecordingStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pollError, setPollError] = useState<string | null>(null);
  const mounted = useRef(false);

  useEffect(() => {
    mounted.current = true;
    return () => { mounted.current = false; };
  }, []);

  useEffect(() => {
    if (busy) return;
    let cancelled = false;
    let timer: number | undefined;
    const refresh = async () => {
      try {
        const next = await analysisRecordingService.status();
        if (!cancelled) {
          setStatus(next);
          setPollError(null);
        }
      } catch (cause) {
        if (!cancelled) setPollError(String(cause));
      } finally {
        if (!cancelled) timer = window.setTimeout(refresh, 1000);
      }
    };
    void refresh();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [busy]);

  const runAction = async (action: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (cause) {
      if (mounted.current) setError(String(cause));
    } finally {
      if (mounted.current) setBusy(false);
    }
  };

  if (status?.available === false) return null;

  const recording = status?.recording ?? false;
  const armed = status?.armed ?? false;
  const Icon = recording ? LoaderCircle : armed ? X : CircleDot;
  const recordingError = error ?? pollError ?? status?.error;

  return (
    <section className="border-t py-5" style={{ borderColor: 'var(--color-border)' }}>
      <h3 className="text-sm font-medium" style={{ color: 'var(--color-text-primary)' }}>
        {t('settings.diagnostics.title')}
      </h3>
      <p className="mt-1 text-xs leading-5" style={{ color: 'var(--color-text-muted)' }}>
        {t('settings.diagnostics.privacy')}
      </p>
      <div className="mt-3 flex flex-wrap justify-end gap-2">
        <Button
          type="button"
          variant="outline"
          className="h-auto min-h-9 rounded-lg whitespace-normal text-left"
          disabled={busy || !status || recording}
          onClick={() => { void runAction(async () => {
            const next = await analysisRecordingService.arm(!armed);
            if (mounted.current) setStatus(next);
          }); }}
        >
          <Icon className={`size-4 shrink-0 ${recording ? 'animate-spin' : ''}`} aria-hidden="true" />
          {t(recording
            ? 'settings.diagnostics.recording'
            : armed ? 'settings.diagnostics.disarm' : 'settings.diagnostics.recordNext')}
        </Button>
        <Button
          type="button"
          variant="outline"
          className="h-auto min-h-9 rounded-lg whitespace-normal text-left"
          disabled={busy || !status?.hasReports}
          onClick={() => { void runAction(analysisRecordingService.openFolder); }}
        >
          <FolderOpen className="size-4 shrink-0" aria-hidden="true" />
          {t('settings.diagnostics.openFolder')}
        </Button>
      </div>
      <div role="status" className="mt-2 text-xs leading-5 break-words" style={{ color: 'var(--color-text-muted)' }}>
        {recording ? status?.lastTitle : armed ? t('settings.diagnostics.armed') : status?.lastOutcome && !recordingError
          ? t(`settings.diagnostics.${status.lastOutcome}`, { title: status.lastTitle ?? '' })
          : null}
      </div>
      {recordingError ? (
        <p role="alert" className="mt-2 text-xs leading-5 break-words" style={{ color: '#b42318' }}>
          {t('settings.diagnostics.error')} {recordingError}
        </p>
      ) : null}
    </section>
  );
}
