import type { TranslationKey } from '../i18n/catalogs';
import type { InferenceState, InferenceReadiness } from '../types';

export interface StatusCopy {
  key: TranslationKey;
  values?: Record<string, string | number>;
}

export function readinessLabelKey(readiness?: InferenceReadiness): TranslationKey {
  switch (readiness) {
    case 'signed_out':
      return 'settings.readiness.signed_out';
    case 'signing_in':
      return 'settings.readiness.signing_in';
    case 'ready':
      return 'settings.readiness.ready';
    case 'error':
      return 'settings.readiness.error';
    case 'unavailable':
      return 'settings.readiness.unavailable';
    default:
      return 'settings.readiness.checking';
  }
}

export function openAiAccountCopy(state?: InferenceState): StatusCopy {
  switch (state?.readiness) {
    case 'signed_out':
      return { key: 'settings.openaiState.signedOut' };
    case 'signing_in':
      return { key: 'settings.openaiState.signingIn' };
    case 'ready':
      if (state.accountEmail) {
        return {
          key: 'settings.openaiState.readyWithEmail',
          values: { email: state.accountEmail },
        };
      }
      return { key: 'settings.openaiState.ready' };
    case 'error':
      return { key: 'settings.openaiState.error' };
    case 'unavailable':
      return { key: 'settings.openaiState.unavailable' };
    default:
      return { key: 'settings.openaiState.checking' };
  }
}
