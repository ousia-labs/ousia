import { analysisChangedNotice } from './analysisSource';

export function AnalysisSourceNotice({ changed, text = analysisChangedNotice }: { changed: boolean; text?: string }) {
  return changed ? <p role="note" data-analysis-source-notice style={{
    margin: '0 0 1rem', fontSize: '0.875em', lineHeight: 1.5,
    color: 'var(--color-text-muted, #737373)',
  }}>{text}</p> : null;
}
