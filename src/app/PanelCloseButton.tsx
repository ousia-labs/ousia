import { X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../components/ui/tooltip';

interface PanelCloseButtonProps {
  onClick: () => void;
  label?: string;
}

export function PanelCloseButton({
  onClick,
  label,
}: PanelCloseButtonProps) {
  const { t } = useTranslation();
  const resolvedLabel = label ?? t('common.close');

  return (
    <TooltipProvider delayDuration={400}>
      <Tooltip>
        <TooltipTrigger asChild>
          <button
            type="button"
            onClick={onClick}
            aria-label={resolvedLabel}
            className="flex h-8 w-8 items-center justify-center rounded-md transition-colors duration-150 enabled:hover:bg-control-hover"
            style={{ color: 'var(--color-text-secondary)' }}
          >
            <X size={18} />
          </button>
        </TooltipTrigger>
        <TooltipContent side="bottom" sideOffset={6}>{resolvedLabel}</TooltipContent>
      </Tooltip>
    </TooltipProvider>
  );
}
