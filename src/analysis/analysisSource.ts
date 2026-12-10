export type AnalysisSource = { title: string; content: string };

export const analysisChangedNotice = 'Your document changed. This analysis is based on the earlier version.';

export function analysisSourceChanged(source: AnalysisSource, current: AnalysisSource): boolean {
  return source.title !== current.title || source.content !== current.content;
}
