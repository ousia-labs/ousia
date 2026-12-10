import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';
import { catalogs } from './catalogs';
import {
  normalizeUiLocale,
  resolveInitialUiLocale,
  type UiLocale,
} from './locale';

const initialLocale = resolveInitialUiLocale(navigator.languages);

void i18n.use(initReactI18next).init({
  resources: Object.fromEntries(
    Object.entries(catalogs).map(([locale, translation]) => [locale, { translation }]),
  ),
  lng: initialLocale,
  fallbackLng: 'en',
  defaultNS: 'translation',
  keySeparator: false,
  initAsync: false,
  interpolation: { escapeValue: false },
});

document.documentElement.lang = initialLocale;

export function currentUiLocale(): UiLocale {
  return normalizeUiLocale(i18n.resolvedLanguage ?? i18n.language) ?? 'en';
}

export async function setUiLocale(locale: UiLocale): Promise<void> {
  document.documentElement.lang = locale;
  await i18n.changeLanguage(locale);
}

export { SUPPORTED_UI_LOCALES, type UiLocale } from './locale';
export default i18n;
