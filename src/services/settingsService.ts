import type { OpenAiCatalog, OpenAiSelection } from '../types/openAiSelection';
import type {
  AppLanguage,
  InferenceSettings,
  InferenceState,
} from '../types';
import { invokeCommand } from './tauri';
import type { WorkingMode } from '../types/settings';

export const settingsService = {
  async setWorkingMode(documentId: string, workingMode: WorkingMode): Promise<WorkingMode> {
    return invokeCommand<WorkingMode>('set_working_mode', { documentId, workingMode });
  },
  async getInferenceState(): Promise<InferenceState> {
    return invokeCommand<InferenceState>('get_inference_state');
  },

  async getInferenceSettings(): Promise<InferenceSettings> {
    return invokeCommand<InferenceSettings>('get_inference_settings');
  },

  async initializeApplicationLanguage(preferredLanguage: AppLanguage): Promise<InferenceSettings> {
    return invokeCommand<InferenceSettings>('initialize_application_language', { preferredLanguage });
  },

  async setApplicationLanguage(language: AppLanguage): Promise<InferenceSettings> {
    return invokeCommand<InferenceSettings>('set_application_language', { language });
  },

  async getOpenAiCatalog(): Promise<OpenAiCatalog> {
    return invokeCommand<OpenAiCatalog>('get_openai_catalog');
  },

  async setOpenAiSelection(selection: OpenAiSelection): Promise<OpenAiCatalog> {
    return invokeCommand<OpenAiCatalog>('set_openai_selection', { selection });
  },

  async startOpenAiLogin(): Promise<string> {
    return invokeCommand<string>('start_openai_login');
  },

  async signOutOpenAi(): Promise<void> {
    return invokeCommand<void>('sign_out_openai');
  },

};
