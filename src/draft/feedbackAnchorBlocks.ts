import type { Node as DocumentNode } from '@tiptap/pm/model';

export interface AnchorRange { from: number; to: number }
interface TextSpan extends AnchorRange { start: number; end: number }
export interface AnchorBlock extends AnchorRange { text: string; index: number; spans: TextSpan[] }

export function feedbackBlocks(document: DocumentNode): AnchorBlock[] {
  const result: AnchorBlock[] = [];
  document.forEach((node, offset, index) => {
    if (!node.isTextblock && !['bulletList', 'orderedList'].includes(node.type.name)) return;
    const spans: TextSpan[] = [];
    const texts: string[] = [];
    let length = 0;
    const append = (block: DocumentNode, from: number) => {
      const text = block.textBetween(0, block.content.size, '\n', '\n');
      if (texts.length) length += 1;
      spans.push({ start: length, end: length + text.length, from, to: from + block.content.size });
      texts.push(text);
      length += text.length;
    };
    if (node.isTextblock) append(node, offset + 1);
    else node.descendants((child, position) => {
      if (child.isTextblock) { append(child, offset + position + 2); return false; }
    });
    result.push({ index, from: offset + 1, to: offset + node.nodeSize - 1,
      text: texts.join('\n'), spans });
  });
  return result;
}

export function quoteRange(block: AnchorBlock, start: number, length: number): AnchorRange | null {
  const from = block.spans.find(span => start >= span.start && start <= span.end);
  const end = start + length;
  const to = block.spans.find(span => end >= span.start && end <= span.end);
  return from && to ? { from: from.from + start - from.start, to: to.from + end - to.start } : null;
}

export function quoteOffsets(block: AnchorBlock, range: AnchorRange): { start: number; end: number } | null {
  const from = block.spans.find(span => range.from >= span.from && range.from <= span.to);
  const to = block.spans.find(span => range.to >= span.from && range.to <= span.to);
  return from && to ? { start: from.start + range.from - from.from, end: to.start + range.to - to.from } : null;
}
