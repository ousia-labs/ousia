import type { ParagraphReference } from '../types';

const REFERENCE_LINK = /\[([^\]\n]+)\]\(ousia-ref:([A-Za-z0-9_-]{1,64})\)/g;
const ORDINAL_LABEL = /^p\d+(?:\s*[\u2013-]\s*p?\d+)?$/i;

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function sourceLabel(reference: ParagraphReference): string {
  const source = reference.targets[0]?.text
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/[*_~`]/g, '')
    .replace(/\s+/g, ' ')
    .trim() ?? '';
  const sentenceEnd = source.search(/[.!?](?:["')])?(?:\s|$)/);
  const sentence = sentenceEnd >= 0 ? source.slice(0, sentenceEnd + 1) : source;
  if (sentence.length <= 110) return sentence;
  const shortened = sentence.slice(0, 107);
  const wordBoundary = shortened.lastIndexOf(' ');
  return `${shortened.slice(0, wordBoundary > 70 ? wordBoundary : 107).trimEnd()}...`;
}

export function paragraphReferenceMarkup(
  text: string,
  references: readonly ParagraphReference[],
): string {
  const referencesById = new Map(references.map((reference) => [reference.id, reference]));
  return text.replace(REFERENCE_LINK, (link, label: string, id: string) => (
    referencesById.has(id)
      ? `<ousia-ref data-id="${id}">${escapeHtml(
        ORDINAL_LABEL.test(label) ? sourceLabel(referencesById.get(id)!) : label,
      )}</ousia-ref>`
      : link
  ));
}

export function referencedParagraphIndices(
  paragraphs: readonly string[],
  reference: ParagraphReference,
  normalizeTarget: (text: string) => string = (text) => text,
): number[] | null {
  const claimed = new Set<number>();
  const resolved: number[] = [];

  for (const target of reference.targets) {
    const targetText = normalizeTarget(target.text);
    let index = target.paragraphIndex;
    if (claimed.has(index) || paragraphs[index] !== targetText) {
      const matches = paragraphs.flatMap((text, candidate) => (
        text === targetText && !claimed.has(candidate) ? [candidate] : []
      ));
      if (matches.length !== 1) return null;
      [index] = matches;
    }
    claimed.add(index);
    resolved.push(index);
  }

  return resolved;
}
