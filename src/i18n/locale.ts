import type { AppLanguage } from '../types/settings';

export const SUPPORTED_UI_LOCALES = ['en', 'de', 'fr', 'es'] as const;
export type UiLocale = AppLanguage;

export function normalizeUiLocale(value: unknown): UiLocale | null {
  if (typeof value !== 'string') return null;
  const language = value.trim().toLowerCase().split(/[-_]/, 1)[0];
  return SUPPORTED_UI_LOCALES.find((locale) => locale === language) ?? null;
}

export function resolveInitialUiLocale(
  browserLanguages: readonly string[],
): UiLocale {
  for (const language of browserLanguages) {
    const normalized = normalizeUiLocale(language);
    if (normalized) return normalized;
  }
  return 'en';
}
