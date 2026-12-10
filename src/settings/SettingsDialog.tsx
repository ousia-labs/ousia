import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '../components/ui/dialog';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '../components/ui/select';
import { Button } from '../components/ui/button';
import { LogIn, LogOut } from 'lucide-react';
import { settingsService } from '../services/settingsService';
import { currentUiLocale, setUiLocale, type UiLocale } from '../i18n';
import type { InferenceReadiness, InferenceState } from '../types';
import { openAiAccountCopy, readinessLabelKey, type StatusCopy } from './statusCopy';
import { AnalysisRecordingSettings } from './AnalysisRecordingSettings';
import { analysisSettingsInstructionKey, isAnalysisSettingsTargetActive, type AnalysisSettingsTarget } from './analysisPrerequisite';
import { OpenAiSelectionFields } from './OpenAiSelectionFields';

function readinessColor(readiness?: InferenceReadiness): string {
  if (readiness === 'ready') return '#137333';
  if (readiness === 'error' || readiness === 'unavailable') return '#b42318';
  return 'var(--color-text-muted)';
}

interface SettingsDialogProps {
  open: boolean;
  attentionTarget: AnalysisSettingsTarget | null;
  onOpenChange: (open: boolean) => void;
}

export function SettingsDialog({ open, attentionTarget, onOpenChange }: SettingsDialogProps) {
  const { t } = useTranslation();
  const [inferenceState, setInferenceState] = useState<InferenceState | null>(null);
  const [language, setLanguage] = useState<UiLocale>(currentUiLocale());
  const [inferenceBusy, setInferenceBusy] = useState(false);
  const [inferenceError, setInferenceError] = useState<string | null>(null);
  const openAiAccountRef = useRef<HTMLDivElement>(null);
  const signInButtonRef = useRef<HTMLButtonElement>(null);
  const focusedAttentionRef = useRef(false);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    let timer: number | undefined;
    setInferenceError(null);
    void settingsService.getInferenceSettings().then(settings => {
      if (!cancelled) setLanguage(settings.language);
    }).catch(error => { if (!cancelled) setInferenceError(String(error)); });
    const refresh = async () => {
      try {
        const state = await settingsService.getInferenceState();
        if (!cancelled) setInferenceState(state);
      } catch (error) {
        if (!cancelled) setInferenceError(String(error));
      } finally {
        if (!cancelled) timer = window.setTimeout(() => void refresh(), 750);
      }
    };
    void refresh();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open]);

  async function action(work: () => Promise<unknown>) {
    setInferenceBusy(true);
    setInferenceError(null);
    try {
      await work();
      setInferenceState(await settingsService.getInferenceState());
    } catch (error) {
      setInferenceError(String(error));
    } finally {
      setInferenceBusy(false);
    }
  }
  const startOpenAiLogin = () => action(settingsService.startOpenAiLogin);
  const signOutOpenAi = () => action(settingsService.signOutOpenAi);
  const changeLanguage = (value: string) => action(async () => {
    const settings = await settingsService.setApplicationLanguage(value as UiLocale);
    setLanguage(settings.language);
    await setUiLocale(settings.language);
  });
  const openAiState = inferenceState ?? undefined;
  const statusText = (copy: StatusCopy) => t(copy.key, copy.values ?? {});
  const openAiCopy = openAiAccountCopy(openAiState);
  const openAiAttention = Boolean(attentionTarget && inferenceState
    && isAnalysisSettingsTargetActive(attentionTarget, inferenceState));
  const attentionInstruction = attentionTarget && inferenceState
    ? t(analysisSettingsInstructionKey(attentionTarget, inferenceState)) : null;

  useEffect(() => {
    if (!open || !attentionTarget) {
      focusedAttentionRef.current = false;
      return;
    }
    if (!openAiAttention || focusedAttentionRef.current) return;
    const frame = window.requestAnimationFrame(() => {
      openAiAccountRef.current?.scrollIntoView({ block: 'center' });
      if (signInButtonRef.current && !signInButtonRef.current.disabled) signInButtonRef.current.focus();
      else openAiAccountRef.current?.focus();
      focusedAttentionRef.current = true;
    });
    return () => window.cancelAnimationFrame(frame);
  }, [open, attentionTarget, openAiAttention]);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        aria-describedby={undefined}
        className="flex max-h-[min(88vh,48rem)] w-[calc(100vw-2rem)] flex-col gap-0 overflow-hidden rounded-xl border-0 bg-white p-0 shadow-[0_24px_64px_rgba(15,23,42,0.16)] sm:max-w-[42rem] [&_[data-slot=dialog-close]]:right-4 [&_[data-slot=dialog-close]]:top-4"
        overlayClassName="bg-black/15 supports-backdrop-filter:backdrop-blur-none"
      >
        <div className="shrink-0 border-b px-6 py-5 pr-14" style={{ borderColor: 'var(--color-border)' }}>
          <DialogHeader className="gap-0">
            <DialogTitle className="text-lg" style={{ color: 'var(--color-text-primary)' }}>
              {t('settings.title')}
            </DialogTitle>
          </DialogHeader>
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto px-6">
          <section className="py-5">
            <div className="flex items-center justify-between gap-6 py-1">
              <label
                htmlFor="interface-language"
                className="text-sm font-medium"
                style={{ color: 'var(--color-text-primary)' }}
              >
                {t('settings.language')}
              </label>
              <Select
                value={language}
                onValueChange={(value) => { void changeLanguage(value); }}
                disabled={inferenceBusy}
              >
                <SelectTrigger id="interface-language" className="h-10 w-44 rounded-lg bg-white">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="en">English</SelectItem>
                  <SelectItem value="de">Deutsch</SelectItem>
                  <SelectItem value="fr">Français</SelectItem>
                  <SelectItem value="es">Español</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </section>

          <section className="border-t py-5" style={{ borderColor: 'var(--color-border)' }}>
            {openAiState?.readiness === 'ready' && <OpenAiSelectionFields
              key={openAiState.accountEmail}
              loadCatalog={settingsService.getOpenAiCatalog}
              saveSelection={settingsService.setOpenAiSelection}
              labels={{ model: t('settings.openaiModel'), reasoning: t('settings.reasoningDepth') }}
            />}
            <div
              ref={openAiAccountRef}
              tabIndex={openAiAttention ? -1 : undefined}
              className={`${openAiState?.readiness === 'ready' ? 'mt-5 border-t pt-5' : ''} ${openAiAttention
                ? '-mx-3 rounded-md bg-neutral-50 px-3 py-3 outline-none focus:ring-2 focus:ring-neutral-300'
                : ''}`}
              style={openAiState?.readiness === 'ready'
                ? { borderColor: 'var(--color-border)' }
                : undefined}
            >
              {openAiAttention && attentionInstruction ? (
                <p role="status" className="mb-3 text-sm font-medium text-neutral-900">
                  {attentionInstruction}
                </p>
              ) : null}
              <div className="flex items-start justify-between gap-6">
                <div className="min-w-0">
                  <p className="text-sm font-medium" style={{ color: 'var(--color-text-primary)' }}>
                    {t('settings.openaiAccount')}
                  </p>
                </div>
                <p
                  aria-live="polite"
                  className="shrink-0 text-xs font-medium"
                  style={{ color: readinessColor(openAiState?.readiness) }}
                >
                  {t(readinessLabelKey(openAiState?.readiness))}
                </p>
              </div>

              {!openAiAttention
                || openAiState?.readiness === 'error'
                || openAiState?.readiness === 'unavailable' ? (
                  <p
                    className="mt-3 text-sm leading-6"
                    style={{
                      color: openAiState?.readiness === 'error'
                        ? '#b42318'
                        : 'var(--color-text-muted)',
                    }}
                  >
                    {statusText(openAiCopy)}
                  </p>
                ) : null}

              {openAiState?.error ? (
                <p className="mt-1 text-xs leading-5" style={{ color: '#b42318' }}>
                  {openAiState.error}
                </p>
              ) : null}

              <div className="mt-4 flex justify-end">
                {openAiState?.readiness === 'ready' ? (
                  <Button
                    type="button"
                    variant="outline"
                    className="h-9 rounded-lg"
                    disabled={inferenceBusy}
                    onClick={() => { void signOutOpenAi(); }}
                  >
                    <LogOut className="size-4" aria-hidden="true" />
                    {t('settings.signOut')}
                  </Button>
                ) : (
                  <Button
                    ref={signInButtonRef}
                    type="button"
                    variant={openAiAttention ? 'default' : 'outline'}
                    className={openAiAttention
                      ? 'h-9 rounded-lg bg-neutral-900 text-white hover:bg-neutral-800'
                      : 'h-9 rounded-lg'}
                    disabled={inferenceBusy || openAiState?.readiness === 'signing_in'}
                    onClick={() => { void startOpenAiLogin(); }}
                  >
                    <LogIn className="size-4" aria-hidden="true" />
                    {openAiState?.readiness === 'signing_in'
                      ? t('settings.waitingBrowser')
                      : t('settings.signIn')}
                  </Button>
                )}
              </div>
            </div>
          </section>
          {inferenceError && <div role="alert" className="mb-5 text-sm leading-6" style={{ color: '#b42318' }}>
            <p>{t('settings.actionErrorSummary')}</p>
            <p className="mt-1 text-xs leading-5">{inferenceError}</p>
          </div>}
          {import.meta.env.DEV && open ? <AnalysisRecordingSettings /> : null}
        </div>
      </DialogContent>
    </Dialog>
  );
}
