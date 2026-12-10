import { Lexer, type Token } from 'marked';
import { documentAction } from './documentLinks';

export function escapeHtml(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

function renderTokens(tokens: Token[], subtitleMigration?: { found: boolean }): string {
  return tokens.map(token => {
    const children = () => renderTokens('tokens' in token ? token.tokens ?? [] : [], subtitleMigration);
    switch (token.type) {
      case 'strong': return `<strong>${children()}</strong>`;
      case 'em': return `<em>${children()}</em>`;
      case 'del': return `<s>${children()}</s>`;
      case 'codespan': return `<code>${escapeHtml(token.text)}</code>`;
      case 'br': return '<br>';
      case 'link': {
        const href = token.href;
        return /^https?:\/\/\S+$/i.test(href) || documentAction(href)
          ? `<a href="${escapeHtml(href).replace(/`/g, '&#96;')}">${children()}</a>`
          : escapeHtml(token.raw);
      }
      case 'html': {
        // Markdown storage permits only the exact underline wrapper.
        // No general HTML, style attributes, events, or arbitrary URLs are rendered.
        const tag = token.raw.toLowerCase();
        if (subtitleMigration && /^<span data-ousia-subtitle(?:="")?>$/.test(tag)) {
          subtitleMigration.found = true;
          return '';
        }
        if (subtitleMigration?.found && tag === '</span>') return '';
        if (tag === '<u>' || tag === '</u>') return tag;
        return escapeHtml(token.raw);
      }
      case 'escape': return escapeHtml(token.raw.slice(1));
      case 'text': return escapeHtml(token.text).replace(/\n/g, '<br>');
      default: return escapeHtml(token.raw);
    }
  }).join('');
}

export function renderInlineMarkdown(text: string, subtitleMigration?: { found: boolean }): string {
  return renderTokens(Lexer.lexInline(text, { gfm: true }), subtitleMigration);
}

export function escapeMarkdownText(text: string): string {
  return text.replace(/[\\`*_[\]~<>#]/g, '\\$&')
    .replace(/(^|\n)([ \t]*)([-+])(?=[ \t]|$)/g, '$1$2\\$3')
    .replace(/(^|\n)([ \t]*\d+)([.)])(?=[ \t]|$)/g, '$1$2\\$3');
}

export function wrapEmphasis(text: string, delimiter: string): string {
  // Markdown emphasis delimiters cannot enclose leading/trailing whitespace.
  const [, before, core, after] = /^(\s*)([\s\S]*?)(\s*)$/.exec(text)!;
  return core ? `${before}${delimiter}${core}${delimiter}${after}` : before + after;
}
