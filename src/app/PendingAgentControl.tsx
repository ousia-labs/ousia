import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { BRAND_GRADIENT } from './GradientRingButton';

export const CANCEL_HOVER_DELAY_MS = 450;

export function useDelayedCancelIntent(enabled: boolean) {
  const [hovered, setHovered] = useState(false);
  const [visible, setVisible] = useState(false);
  const [hasLeft, setHasLeft] = useState(false);

  useEffect(() => {
    if (!enabled) {
      setHasLeft(false);
      setVisible(false);
      return;
    }
    if (!hovered) {
      setVisible(false);
      return;
    }
    if (hasLeft) return;

    const timeout = window.setTimeout(() => setVisible(true), CANCEL_HOVER_DELAY_MS);
    return () => window.clearTimeout(timeout);
  }, [enabled, hovered, hasLeft]);

  return {
    visible: enabled && hovered && (hasLeft || visible),
    onMouseEnter: () => setHovered(true),
    onMouseLeave: () => {
      if (enabled) setHasLeft(true);
      setHovered(false);
      setVisible(false);
    },
  };
}

export function PendingAgentControl({
  cancelling,
  onCancel,
}: {
  cancelling: boolean;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const canCancel = !cancelling;
  const cancelIntent = useDelayedCancelIntent(canCancel);
  const currentLabel = cancelling ? t('workspace.cancelling') : t('conversation.thinking');

  return (
    <>
      <button
        type="button"
        disabled={cancelling}
        data-running="true"
        data-can-cancel={canCancel}
        data-cancel-visible={cancelIntent.visible}
        aria-label={cancelling ? currentLabel : t('common.cancel')}
        onClick={onCancel}
        onMouseEnter={cancelIntent.onMouseEnter}
        onMouseLeave={cancelIntent.onMouseLeave}
        className="analysis-command inline-flex min-w-0 items-center gap-2 rounded-md px-2 py-1.5 text-left transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-neutral-300 disabled:cursor-default"
        style={{ color: 'var(--color-text-muted)' }}
      >
        <span className="pending-agent-symbol" aria-hidden="true">
          <span className="pending-agent-ring" style={{ backgroundImage: BRAND_GRADIENT }} />
          <span className="pending-agent-stop" />
        </span>
        <span className="grid min-w-0 text-sm" aria-hidden="true">
          <span className="analysis-progress-label col-start-1 row-start-1 truncate">
            {currentLabel}
          </span>
          <span className="analysis-cancel-label col-start-1 row-start-1 truncate">
            {t('common.cancel')}
          </span>
        </span>
      </button>
      <span className="sr-only" role="status">{currentLabel}</span>
    </>
  );
}
