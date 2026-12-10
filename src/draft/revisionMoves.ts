import type { GuidedProposal, ParagraphEdit } from '../types/guided';

interface ParagraphIdentity {
  id: string;
}

export interface ParagraphTransitionPosition {
  paragraphId: string;
  fromIndex: number;
  toIndex: number;
}

export type ParagraphMovePosition = ParagraphTransitionPosition;

export function markdownParagraphs(content: string) {
  const paragraphs = content
    .split('\n\n')
    .map((paragraph) => paragraph.trim())
    .filter(Boolean);
  return paragraphs.length ? paragraphs : [''];
}

function replacementCount(edit: ParagraphEdit) {
  return markdownParagraphs(edit.replacement).filter(Boolean).length;
}

function finalParagraphOrder(proposal: GuidedProposal) {
  const paragraphs: ParagraphIdentity[] = markdownParagraphs(proposal.before.content)
    .map((_, index) => ({ id: `p${index + 1}` }));

  for (const move of proposal.moves) {
    const sourceIndex = paragraphs.findIndex((paragraph) => paragraph.id === move.paragraphId);
    if (sourceIndex < 0) continue;
    const [source] = paragraphs.splice(sourceIndex, 1);
    const targetIndex = paragraphs.findIndex((paragraph) => paragraph.id === move.targetParagraphId);
    if (targetIndex < 0) continue;
    paragraphs.splice(move.placement === 'before' ? targetIndex : targetIndex + 1, 0, source);
  }

  proposal.edits.forEach((edit, editIndex) => {
    if (edit.paragraphId === 'title') return;
    const index = paragraphs.findIndex((paragraph) => paragraph.id === edit.paragraphId);
    if (index < 0) return;
    const replacements = Array.from({ length: replacementCount(edit) }, (_, part) => ({
      id: `inserted:${editIndex}:${part}`,
    }));
    if (edit.kind === 'replace') paragraphs.splice(index, 1, ...replacements);
    if (edit.kind === 'insert_before') paragraphs.splice(index, 0, ...replacements);
    if (edit.kind === 'insert_after') paragraphs.splice(index + 1, 0, ...replacements);
  });

  return paragraphs;
}

export function paragraphMovePositions(
  proposal: GuidedProposal,
  direction: 'keep' | 'undo' = 'keep',
): ParagraphMovePosition[] {
  const moved = new Set(proposal.moves.map((move) => move.paragraphId));
  return paragraphTransitionPositions(proposal, direction)
    .filter((position) => moved.has(position.paragraphId));
}

export function paragraphTransitionPositions(
  proposal: GuidedProposal,
  direction: 'keep' | 'undo' = 'keep',
): ParagraphTransitionPosition[] {
  const original = markdownParagraphs(proposal.before.content)
    .map((_, index) => `p${index + 1}`);
  const final = finalParagraphOrder(proposal).map((paragraph) => paragraph.id);
  return original.flatMap((paragraphId, originalIndex) => {
    const finalIndex = final.indexOf(paragraphId);
    if (originalIndex < 0 || finalIndex < 0) return [];
    return [{
      paragraphId,
      fromIndex: direction === 'keep' ? originalIndex : finalIndex,
      toIndex: direction === 'keep' ? finalIndex : originalIndex,
    }];
  });
}
