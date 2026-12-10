import { Readability } from '@mozilla/readability';
import DOMPurify from 'dompurify';
import { editorHtmlToMarkdown, normalizeMarkdownBlocks } from '../draft/markdown';

export interface CapturedArticle { ticket: string; url: string; html: string }
export interface ExtractedArticle {
  title: string;
  originalTitle: string;
  markdown: string;
}

export function articleUrl(value: string): string {
  let url: URL;
  try { url = new URL(value.trim()); } catch { throw new Error('import.invalidUrl'); }
  if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password || value.length > 8192) {
    throw new Error('import.invalidUrl');
  }
  return url.href;
}

function limits(doc: Document) {
  const all = doc.getElementsByTagName('*');
  if (all.length > 50_000) throw new Error('import.resourceLimit');
  for (const element of all) {
    let depth = 0;
    for (let parent = element.parentElement; parent; parent = parent.parentElement) {
      if (++depth > 200) throw new Error('import.resourceLimit');
    }
  }
}

/** Only call in the network-disabled processor, never in the source website. */
export function extractArticle(input: CapturedArticle): ExtractedArticle {
  const url = articleUrl(input.url);
  if (new TextEncoder().encode(input.html).length > 4_000_000) throw new Error('import.resourceLimit');
  const doc = new DOMParser().parseFromString(input.html, 'text/html');
  limits(doc);
  doc.querySelectorAll('base, script, form, input, button, textarea, select, object, embed').forEach(n => n.remove());
  // A real <base> is deliberately forbidden by the processor CSP. Supply the
  // detached document's metadata directly so Readability resolves against the
  // captured website, never the processor's local origin.
  Object.defineProperty(doc, 'documentURI', { value: url });
  Object.defineProperty(doc, 'baseURI', { value: url });
  const article = new Readability(doc, {
    maxElemsToParse: 50_000, charThreshold: 120, serializer: node => node as HTMLElement,
  }).parse();
  if (!article?.content || (article.textContent?.trim().length ?? 0) < 120) throw new Error('import.noArticle');
  const root = article.content;
  root.querySelectorAll('img, picture, video, audio, iframe, canvas, svg').forEach(node => node.remove());
  root.querySelectorAll('table').forEach(table => {
    const replacement = doc.createElement('div');
    table.querySelectorAll('tr').forEach(row => {
      const p = doc.createElement('p');
      p.textContent = Array.from(row.children).map(cell => cell.textContent?.trim() ?? '').join(' | ');
      replacement.append(p);
    });
    table.replaceWith(replacement);
  });
  root.querySelectorAll('math').forEach(math => {
    const span = doc.createElement('span'); span.textContent = math.textContent; math.replaceWith(span);
  });
  const originalTitle = [...(article.title ?? '').trim()].slice(0, 2048).join('');
  for (const heading of root.querySelectorAll('h1,h2,h3,h4,h5,h6')) {
    const h2 = doc.createElement('h2');
    h2.append(...Array.from(heading.childNodes)); heading.replaceWith(h2);
  }
  const first = root.querySelector('h2,p,ul,ol,pre,blockquote');
  if (first?.tagName === 'H2' && first.textContent?.trim().toLowerCase() === originalTitle.toLowerCase()) first.remove();
  for (const link of root.querySelectorAll('a')) {
    try { link.setAttribute('href', articleUrl(new URL(link.getAttribute('href') ?? '', url).href)
      .replace(/[()]/g, character => character === '(' ? '%28' : '%29')); }
    catch { link.removeAttribute('href'); }
  }
  for (const element of root.querySelectorAll('article,section,figure,figcaption,header,footer')) {
    const div = doc.createElement('div'); div.append(...Array.from(element.childNodes)); element.replaceWith(div);
  }
  // HTML source indentation is not an authored hard break. Keep explicit <br>
  // elements and code whitespace, while matching ordinary browser text flow.
  const walker = doc.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let text: Node | null;
  while ((text = walker.nextNode())) {
    if (!text.parentElement?.closest('pre,code')) text.textContent = text.textContent?.replace(/[ \t\r\n\f]+/g, ' ') ?? '';
  }
  const clean = DOMPurify.sanitize(root.innerHTML, {
    ALLOWED_TAGS: ['div','p','br','h2','ul','ol','li','strong','b','em','i','u','s','del','strike','a','blockquote','pre','code','hr','span'],
    ALLOWED_ATTR: ['href','start'], ALLOW_DATA_ATTR: false, ALLOW_ARIA_ATTR: false,
  });
  const markdown = normalizeMarkdownBlocks(editorHtmlToMarkdown(clean));
  if (markdown.trim().length < 120) throw new Error('import.noArticle');
  if (new TextEncoder().encode(markdown).length > 2_000_000) throw new Error('import.resourceLimit');
  return { originalTitle, title: [...originalTitle].slice(0, 80).join(''), markdown };
}
