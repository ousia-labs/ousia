import { Lexer, type Token, type Tokens } from 'marked';
import { escapeHtml, renderInlineMarkdown } from './inlineMarkdown';

export function isListStart(line: string): boolean {
  return /^[ \t]*(?:[-+*]|\d{1,9}[.)])(?:[ \t]+|$)/.test(line);
}

function renderListContents(tokens: Token[]): string {
  return tokens.map(token => {
    switch (token.type) {
      case 'list': return renderList(token as Tokens.List);
      case 'space': return '';
      case 'paragraph':
      case 'text': return `<p>${renderInlineMarkdown(token.text)}</p>`;
      case 'code': return `<pre><code>${escapeHtml(token.text)}</code></pre>`;
      case 'blockquote': return `<blockquote>${renderListContents(token.tokens ?? [])}</blockquote>`;
      case 'heading': return token.depth === 2
        ? `<h2>${renderInlineMarkdown(token.text)}</h2>`
        : `<p>${renderInlineMarkdown(token.raw.trim())}</p>`;
      case 'hr': return '<hr>';
      default: return `<p>${renderInlineMarkdown(token.raw.trim())}</p>`;
    }
  }).join('');
}

function renderList(token: Tokens.List): string {
  const tag = token.ordered ? 'ol' : 'ul';
  const start = token.ordered && token.start !== 1 ? ` start="${Number(token.start)}"` : '';
  return `<${tag}${start}>${token.items.map(item => `<li>${renderListContents(item.tokens)}</li>`).join('')}</${tag}>`;
}

export function parseListBlock(lines: string[], index: number): { html: string; next: number } | undefined {
  if (!isListStart(lines[index])) return;
  let end = index;
  // Internal blank lines are indented in canonical list Markdown. An actual
  // empty line separates top-level source blocks and must not merge two lists.
  while (end < lines.length && lines[end] !== '') end += 1;
  // Only ordinary lists are supported: checkbox-looking text stays literal.
  const token = Lexer.lex(lines.slice(index, end).join('\n'), { gfm: false })[0];
  if (token?.type !== 'list') return;
  const consumed = token.raw.replace(/\n+$/, '').split('\n').length;
  return { html: renderList(token as Tokens.List), next: index + consumed };
}

export function serializeList(node: HTMLElement, serializeBlock: (child: ChildNode) => string[]): string {
  const ordered = node.tagName.toLowerCase() === 'ol';
  const requestedStart = Number(node.getAttribute('start') ?? 1);
  const start = Number.isSafeInteger(requestedStart) && requestedStart >= 0 ? requestedStart : 1;
  return Array.from(node.children).filter(child => child.tagName.toLowerCase() === 'li').map((item, index) => {
    const prefix = ordered ? `${start + index}. ` : '- ';
    const text = Array.from(item.childNodes).flatMap(serializeBlock).join('\n\n');
    const [first = '', ...rest] = text.split('\n');
    // Indent even empty continuation lines: a whole list remains one source
    // paragraph for analysis and revisions, including nested/loose items.
    return [`${prefix}${first}`.trimEnd(), ...rest.map(line => ' '.repeat(prefix.length) + line)].join('\n');
  }).join('\n');
}
