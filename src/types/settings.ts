import type { OpenAiSelection } from './openAiSelection';
export type InferenceProvider = 'openai';
export type WorkingMode = 'feedback' | 'guided';

export interface InferenceProvenance {
  provider: InferenceProvider;
  model: string;
}

export type InferenceReadiness =
  | 'signed_out'
  | 'signing_in'
  | 'unavailable'
  | 'ready'
  | 'error';

export interface InferenceState {
  label: string;
  readiness: InferenceReadiness;
  accountEmail: string | null;
  model: string | null;
  error: string | null;
  lastCheckedAt: string;
}

export interface InferenceSettings {
  language: AppLanguage;
  openAiSelection: OpenAiSelection | null;
}

export type AppLanguage = 'en' | 'de' | 'fr' | 'es';
