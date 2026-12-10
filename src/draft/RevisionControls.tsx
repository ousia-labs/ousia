import { ArrowLeft, ArrowRight, Check, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';
import { useGuidedStore } from '../stores/guidedStore';
import type { RevisionDisplay } from './revisionPreview';

export interface RevisionControlsProps {
  documentId: string;
  proposalId: string;
  canKeep: boolean;
  readOnly: boolean;
  display: RevisionDisplay;
  onDisplayChange: (display: RevisionDisplay) => void;
}

export function RevisionControls({ documentId, proposalId, canKeep, readOnly, display, onDisplayChange }: RevisionControlsProps) {
  const { t } = useTranslation();
  const changing = useGuidedStore((state) => state.byDocumentId[documentId]?.changing ?? false);
  const controls = [
    {
      Icon: display === 'proposed' ? ArrowLeft : ArrowRight,
      label: t(display === 'proposed' ? 'guided.before' : 'guided.after'),
      disabled: false,
      action: () => onDisplayChange(display === 'proposed' ? 'original' : 'proposed'),
    },
    {
      Icon: X, label: t('guided.reject'), disabled: readOnly || changing,
      action: () => { void useGuidedStore.getState().revise(documentId, proposalId, 'reject'); },
    },
    {
      Icon: Check, label: t('guided.keep'), disabled: readOnly || changing || !canKeep,
      action: () => { void useGuidedStore.getState().revise(documentId, proposalId, 'keep'); },
    },
  ];
  return <TooltipProvider delayDuration={400}>
    <div className="mb-1 flex justify-end gap-1" contentEditable={false}>
      {controls.map(({ Icon, label, disabled, action }) => <Tooltip key={label}>
        <TooltipTrigger asChild>
          <button type="button" aria-label={label} disabled={disabled}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md text-neutral-500 transition-colors enabled:hover:bg-control-hover enabled:hover:text-neutral-900 disabled:opacity-40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-400"
            onMouseDown={(event) => event.preventDefault()}
            onClick={(event) => { event.preventDefault(); event.stopPropagation(); action(); }}>
            <Icon size={16} aria-hidden="true" />
          </button>
        </TooltipTrigger>
        <TooltipContent side="top" sideOffset={6}>{label}</TooltipContent>
      </Tooltip>)}
    </div>
  </TooltipProvider>;
}
