import type { TranslationKey } from '../i18n/catalogs';
import type { InferenceState } from '../types';

export type AnalysisSettingsTarget = 'openai_account';

export function resolveAnalysisSettingsTarget(state: InferenceState): AnalysisSettingsTarget | null {
  return state.readiness === 'ready' ? null : 'openai_account';
}

export function isAnalysisSettingsTargetActive(_target: AnalysisSettingsTarget, state: InferenceState): boolean {
  return state.readiness !== 'ready';
}

export function analysisSettingsInstructionKey(_target: AnalysisSettingsTarget, state: InferenceState): TranslationKey {
  return state.readiness === 'signing_in'
    ? 'settings.analysisRequirement.openaiSigningIn'
    : 'settings.analysisRequirement.openaiSignIn';
}
