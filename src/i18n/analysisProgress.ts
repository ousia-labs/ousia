import type { AnalysisProgress } from '../types';
import type { TranslationKey } from './catalogs';

const stageKeys: Record<AnalysisProgress['stage'], TranslationKey> = {
  assessing_perspectives: 'analysis.progress.assessingPerspectives',
  mapping_argument: 'analysis.progress.mappingArgument',
  checking_findings: 'analysis.progress.checkingFindings',
  reviewing_expression: 'analysis.progress.reviewingExpression',
  creating_overview: 'analysis.progress.creatingOverview',
  comparing_analyses: 'analysis.progress.comparingAnalyses',
};

export function analysisProgressKey(progress: AnalysisProgress): TranslationKey {
  return progress.state === 'completed' ? 'analysis.progress.complete' : stageKeys[progress.stage];
}
