import type { ReactNode } from 'react';

interface DraftViewportProps {
  draft: ReactNode;
  panel?: ReactNode | null;
  panelOpen?: boolean;
}

export function DraftViewport({
  draft,
  panel,
  panelOpen = false,
}: DraftViewportProps) {
  const hasPanel = Boolean(panel);
  const panelVisible = hasPanel && panelOpen;
  return (
    <div className="relative h-full min-h-0 min-w-0 overflow-hidden">
      <div className="flex h-full min-h-0 min-w-0 overflow-hidden">
        <div className="min-h-0 min-w-0 flex-1 overflow-hidden">
          {draft}
        </div>
        {panelVisible ? (
          <div
            className="analysis-surface draft-right-workspace min-h-0 shrink-0 overflow-hidden"
            style={{
              backgroundColor: 'var(--color-bg-primary)',
            }}
          >
            <div className="h-full min-h-0 w-full">
              {panel}
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
