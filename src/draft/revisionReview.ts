import type { GuidedProposal, GuidedState } from '../types/guided';

export function pendingReviews(state: GuidedState | null | undefined): GuidedProposal[] {
  return state?.conversation?.proposals.filter((proposal) =>
    proposal.snapshotId === state.conversation?.snapshotId
    && (proposal.status === 'pending' || proposal.status === 'stale')) ?? [];
}

export function latestReviewId(state: GuidedState): string | null {
  const pending = pendingReviews(state);
  return pending[pending.length - 1]?.id ?? null;
}

export function reviewBatch(state: GuidedState | null | undefined, reviewId: string | null | undefined) {
  const pending = pendingReviews(state);
  const selected = pending.find((proposal) => proposal.id === reviewId) ?? pending[pending.length - 1];
  return pending.filter((proposal) => proposal.messageId === selected?.messageId);
}
