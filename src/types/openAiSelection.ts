export interface OpenAiSelection {
  model: string;
  reasoningEffort: string;
}

export interface OpenAiModelChoice {
  id: string;
  displayName: string;
  description: string;
  isDefault: boolean;
  defaultReasoningEffort: string;
  supportedReasoningEfforts: { id: string; description: string }[];
  reasoningEffortOnSelect: string | null;
}

export interface OpenAiCatalog {
  models: OpenAiModelChoice[];
  selection: OpenAiSelection | null;
  status: 'ready' | 'needs_selection' | 'unavailable' | 'error';
  error: string | null;
  freshness: 'codex_managed_snapshot' | 'unknown';
}
