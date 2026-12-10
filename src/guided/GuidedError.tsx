import { useTranslation } from 'react-i18next';
import type { TranslationKey } from '../i18n/catalogs';

export function GuidedError({ error }: { error: string | null }) {
  const { t, i18n } = useTranslation();
  if (!error) return null;
  const known = error.startsWith('guided.') && i18n.exists(error);
  return <div role="alert" className="border-l-2 border-red-600 pl-3 text-sm leading-6 text-red-800">
    <p>{t(known ? error as TranslationKey : 'guided.failed')}</p>
    {!known ? <p className="mt-1 break-words text-xs [overflow-wrap:anywhere]">{error}</p> : null}
  </div>;
}
