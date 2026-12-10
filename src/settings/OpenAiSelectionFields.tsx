import { useEffect, useId, useRef, useState } from 'react';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '../components/ui/select';
import type { OpenAiCatalog, OpenAiSelection } from '../types/openAiSelection';

interface Props {
  loadCatalog: () => Promise<OpenAiCatalog>;
  saveSelection: (selection: OpenAiSelection) => Promise<OpenAiCatalog>;
  labels: { model: string; reasoning: string };
}

/** Model and reasoning choices come from the backend catalog. */
export function OpenAiSelectionFields({ loadCatalog, saveSelection, labels }: Props) {
  const id = useId();
  const [catalog, setCatalog] = useState<OpenAiCatalog | null>(null);
  const [draft, setDraft] = useState<OpenAiSelection | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const pending = useRef(false);
  const generation = useRef(0);

  async function run(operation: () => Promise<OpenAiCatalog>) {
    if (pending.current) return;
    pending.current = true;
    const current = ++generation.current;
    setBusy(true); setError('');
    try {
      const next = await operation();
      if (generation.current === current) {
        setCatalog(next); setDraft(next.selection); setError(next.error ?? '');
      }
    } catch (e) {
      if (generation.current === current) setError(String(e));
    } finally {
      if (generation.current === current) { pending.current = false; setBusy(false); }
    }
  }

  useEffect(() => {
    pending.current = false;
    void run(loadCatalog);
    return () => { generation.current++; pending.current = false; };
  }, [loadCatalog]);

  const selected = catalog?.models.find(model => model.id === draft?.model);
  return <div className="openai-selection-fields" aria-busy={busy}>
    <div className="settings-select-row flex items-center justify-between gap-6 py-1">
      <label htmlFor={`${id}-model`} className="text-sm font-medium" style={{ color: 'var(--color-text-primary)' }}>
        {labels.model}
      </label>
      <Select disabled={busy || !catalog?.models.length} value={draft?.model ?? ''}
        onValueChange={value => {
          const model = catalog?.models.find(model => model.id === value);
          if (!model) return;
          const next = { model: model.id, reasoningEffort: model.reasoningEffortOnSelect ?? '' };
          setDraft(next);
          if (next.reasoningEffort) void run(() => saveSelection(next));
        }}>
        <SelectTrigger id={`${id}-model`} className="h-10 w-44 rounded-lg bg-white">
          <SelectValue />
        </SelectTrigger>
        <SelectContent className="settings-select-menu">
          {draft?.model && !selected && <SelectItem value={draft.model} disabled>{draft.model}</SelectItem>}
          {catalog?.models.map(model => <SelectItem key={model.id} value={model.id}>{model.displayName}</SelectItem>)}
        </SelectContent>
      </Select>
    </div>
    <div className="settings-select-row flex items-center justify-between gap-6 py-1">
      <label htmlFor={`${id}-reasoning`} className="text-sm font-medium" style={{ color: 'var(--color-text-primary)' }}>
        {labels.reasoning}
      </label>
      <Select disabled={busy || !selected} value={draft?.reasoningEffort ?? ''}
        onValueChange={value => {
          if (draft) void run(() => saveSelection({ ...draft, reasoningEffort: value }));
        }}>
        <SelectTrigger id={`${id}-reasoning`} className="h-10 w-44 rounded-lg bg-white">
          <SelectValue />
        </SelectTrigger>
        <SelectContent className="settings-select-menu">
          {draft?.reasoningEffort && !selected?.supportedReasoningEfforts.some(e => e.id === draft.reasoningEffort)
            && <SelectItem value={draft.reasoningEffort} disabled>{draft.reasoningEffort}</SelectItem>}
          {selected?.supportedReasoningEfforts.map(effort => <SelectItem key={effort.id} value={effort.id}>{effort.id}</SelectItem>)}
        </SelectContent>
      </Select>
    </div>
    {error && <p role="alert" className="settings-field-error mt-2 text-xs leading-5 break-words" style={{ color: 'var(--error, #b42318)' }}>{error}</p>}
  </div>;
}
