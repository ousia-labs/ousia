import type { FeedbackItem } from '../types/analysis';

export const FEEDBACK_MARKER_SIZE = 28;
export const FEEDBACK_MARKER_GAP = 9;

export function feedbackMarkerStackHeight(itemCount: number) {
  return itemCount * FEEDBACK_MARKER_SIZE
    + Math.max(0, itemCount - 1) * FEEDBACK_MARKER_GAP;
}

export interface FeedbackMarkerGroup {
  key: string;
  blockIndex?: number;
  items: FeedbackItem[];
}

export function documentFeedbackItems(group: FeedbackMarkerGroup): FeedbackItem[] {
  if (group.blockIndex !== undefined) return group.items;
  const causeOrder = { why: 2, what: 3, needs: 4, how: 5 } as const;
  const order = (item: FeedbackItem) => {
    if (item.layer === 'cause') return causeOrder[item.cause ?? 'why'];
    return item.documentKind === 'coherence' ? 0 : item.documentKind === 'cohesion' ? 1 : 6;
  };
  return [...group.items].sort((a, b) => order(a) - order(b) || a.rank - b.rank);
}

export function groupFeedback(
  items: FeedbackItem[],
  scope: 'document' | 'body',
  blockFor: (id: string) => number | undefined,
): FeedbackMarkerGroup[] {
  const groups = new Map<string, FeedbackMarkerGroup>();
  for (const item of [...items].filter((item) => item.status === 'active').sort((a, b) => a.rank - b.rank)) {
    const blockIndex = item.layer === 'document' || item.layer === 'cause'
      ? undefined
      : blockFor(item.id);
    if (blockIndex === undefined && item.layer !== 'document' && item.layer !== 'cause') continue;
    if ((scope === 'document') !== (blockIndex === undefined)) continue;
    const key = blockIndex === undefined ? 'document' : `block:${blockIndex}`;
    const group = groups.get(key) ?? { key, blockIndex, items: [] };
    group.items.push(item);
    groups.set(key, group);
  }
  const order = (item: FeedbackItem) => item.documentKind === 'coherence' ? 0 : item.documentKind === 'cohesion' ? 1 : 2;
  return [...groups.values()].map((group) => ({
    ...group,
    items: group.items.sort((a, b) => order(a) - order(b) || a.rank - b.rank),
  }));
}
