import { escapeHtml, escapeMarkdownText, renderInlineMarkdown, wrapEmphasis } from './inlineMarkdown';
import { isListStart, parseListBlock, serializeList } from './listMarkdown';

function normalizeNewlines(text: string): string {
  return text.replace(/\r\n?/g, '\n');
}

function isBlank(line: string): boolean {
  return line.trim().length === 0;
}

function isLikelyBlockStart(line: string): boolean {
  const trimmed = line.trim();
  return (
    /^>\s?/.test(trimmed) ||
    /^##(?:\s|$)/.test(trimmed) ||
    isListStart(line) ||
    /^```/.test(trimmed) ||
    /^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)
  );
}

function renderParagraph(lines: string[]): string {
  const text = lines.join('\n');
  // One-way normalization of existing subtitles; never create inline subtitles.
  // Keep the entire paragraph, including text outside the old exact wrapper.
  const subtitleMigration = { found: false };
  const inline = renderInlineMarkdown(text, subtitleMigration);
  const tag = subtitleMigration.found ? 'h2' : 'p';
  return `<${tag}>${inline}</${tag}>`;
}

function prefixBlockquote(block: string): string {
  return block
    .split('\n')
    .map((line) => `> ${line}`)
    .join('\n');
}

function serializeInline(node: ChildNode): string {
  if (node.nodeType === Node.TEXT_NODE) {
    return escapeMarkdownText(node.textContent ?? '');
  }

  if (!(node instanceof HTMLElement)) {
    return '';
  }

  const tag = node.tagName.toLowerCase();
  if (tag === 'br') return '\n';
  if (tag === 'code') {
    const text = node.textContent ?? '';
    const fence = '`'.repeat(Math.max(0, ...(text.match(/`+/g) ?? []).map(run => run.length)) + 1);
    const padding = text.startsWith('`') || text.endsWith('`') ? ' ' : '';
    return `${fence}${padding}${text}${padding}${fence}`;
  }
  const inner = Array.from(node.childNodes).map(serializeInline).join('');
  if (tag === 'strong' || tag === 'b') return wrapEmphasis(inner, '**');
  if (tag === 'em' || tag === 'i') return wrapEmphasis(inner, '*');
  if (tag === 's' || tag === 'strike' || tag === 'del') return wrapEmphasis(inner, '~~');
  if (tag === 'u') return `<u>${inner}</u>`;
  if (tag === 'a') {
    const href = node.getAttribute('href');
    return href ? `[${inner}](${href})` : inner;
  }

  return inner;
}

function serializeBlock(node: ChildNode): string[] {
  if (node.nodeType === Node.TEXT_NODE) {
    const text = (node.textContent ?? '').trim();
    return text ? [text] : [];
  }

  if (!(node instanceof HTMLElement)) {
    return [];
  }

  const tag = node.tagName.toLowerCase();

  if (tag === 'p') {
    const text = Array.from(node.childNodes).map(serializeInline).join('').trim();
    return text ? [text] : [];
  }

  if (tag === 'h2') {
    const text = Array.from(node.childNodes).map(serializeInline).join('').trim();
    return [`##${text ? ` ${text}` : ''}`];
  }

  if (tag === 'ul' || tag === 'ol') {
    return [serializeList(node, serializeBlock)];
  }

  if (tag === 'li') {
    const text = Array.from(node.childNodes).flatMap(serializeBlock).join('\n').trim();
    return text ? [text] : [];
  }

  if (tag === 'blockquote') {
    const innerBlocks = Array.from(node.childNodes).flatMap(serializeBlock);
    return innerBlocks.length > 0 ? [prefixBlockquote(innerBlocks.join('\n\n'))] : [];
  }

  if (tag === 'pre') {
    const code = node.textContent?.replace(/\n$/, '') ?? '';
    return [`\`\`\`\n${code}\n\`\`\``];
  }

  if (tag === 'hr') {
    return ['---'];
  }

  if (tag === 'div') {
    return Array.from(node.childNodes).flatMap(serializeBlock);
  }

  const text = Array.from(node.childNodes).map(serializeInline).join('').trim();
  return text ? [text] : [];
}

export function markdownToEditorHtml(content: string): string {
  const normalized = normalizeNewlines(content).trim();
  if (!normalized) {
    return '';
  }

  const lines = normalized.split('\n');
  const blocks: string[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];

    if (isBlank(line)) {
      i += 1;
      continue;
    }

    const trimmed = line.trim();

    if (/^##(?:\s|$)/.test(trimmed)) {
      const headingLines = [trimmed.replace(/^##\s?/, '')];
      i += 1;
      // Editor hard breaks remain within their heading block on round-trip.
      while (i < lines.length && !isBlank(lines[i]) && !isLikelyBlockStart(lines[i])) {
        headingLines.push(lines[i]);
        i += 1;
      }
      blocks.push(`<h2>${renderInlineMarkdown(headingLines.join('\n'))}</h2>`);
      continue;
    }

    if (/^```/.test(trimmed)) {
      i += 1;
      const codeLines: string[] = [];
      while (i < lines.length && !/^```/.test(lines[i].trim())) {
        codeLines.push(lines[i]);
        i += 1;
      }
      if (i < lines.length) {
        i += 1;
      }
      blocks.push(`<pre><code>${escapeHtml(codeLines.join('\n'))}</code></pre>`);
      continue;
    }

    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      blocks.push('<hr>');
      i += 1;
      continue;
    }

    if (/^>\s?/.test(trimmed)) {
      const quoteLines: string[] = [];
      while (i < lines.length) {
        const current = lines[i].trim();
        if (!/^>\s?/.test(current)) {
          break;
        }
        quoteLines.push(current.replace(/^>\s?/, ''));
        i += 1;
      }
      blocks.push(`<blockquote>${markdownToEditorHtml(quoteLines.join('\n\n'))}</blockquote>`);
      continue;
    }

    const list = parseListBlock(lines, i);
    if (list) {
      blocks.push(list.html);
      i = list.next;
      continue;
    }

    const paragraphLines = [line];
    i += 1;
    while (i < lines.length) {
      if (isBlank(lines[i])) {
        break;
      }
      if (isLikelyBlockStart(lines[i])) {
        break;
      }
      paragraphLines.push(lines[i]);
      i += 1;
    }
    blocks.push(renderParagraph(paragraphLines));
  }

  return blocks.join('');
}

export function normalizeMarkdownBlocks(content: string): string {
  const normalized = normalizeNewlines(content).trim();
  if (!normalized) {
    return '';
  }
  return editorHtmlToMarkdown(markdownToEditorHtml(normalized));
}

export function editorHtmlToMarkdown(content: string): string {
  const normalized = normalizeNewlines(content).trim();
  if (!normalized) {
    return '';
  }

  const doc = new DOMParser().parseFromString(normalized, 'text/html');
  const blocks = Array.from(doc.body.childNodes).flatMap(serializeBlock);

  return blocks
    .map((block) => block.trimEnd())
    .filter((block, index, all) => block.length > 0 || (index > 0 && index < all.length - 1))
    .join('\n\n')
    .trim();
}
