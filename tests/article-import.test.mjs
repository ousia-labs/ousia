// Functional DOM/CSP checks against the real processor entry point. No screenshots.
import assert from 'node:assert/strict';
import { before, after, test } from 'node:test';
import { chromium, expect } from '@playwright/test';
import { createServer } from 'vite';

let server, browser, origin;
before(async () => {
  server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false }, logLevel: 'error' });
  await server.listen(); origin = `http://127.0.0.1:${server.httpServer.address().port}`;
  browser = await chromium.launch({ channel: 'chrome', headless: true });
});
after(async () => { await browser?.close(); await server?.close(); });
const prose = 'Writing develops an idea through clear claims, supporting reasons, and careful attention to what follows from them. A reader needs enough context to understand why the conclusion matters and how the argument supports it.';
const article = extra => `<html><head><title>An essay</title></head><body><nav>Navigation</nav><article><h1>An essay</h1><p>${prose}</p>${extra}<p>${prose}</p></article></body></html>`;
async function extract(html, check, url = 'https://example.org/essays/page') {
  const page = await browser.newPage();
  const requests = [];
  page.on('request', request => { if (request.url().includes('/tracking')) requests.push(request.url()); });
  await page.addInitScript(() => {
    window.__TAURI_INTERNALS__ = { invoke: async (command, args) => {
      if (command === 'article_processor_ready') window.ready = true;
      if (command === 'article_process_result') window.result = args;
    } };
  });
  try {
    await page.goto(`${origin}/article-process.html`);
    await expect.poll(() => page.evaluate(() => !!window.ready)).toBe(true);
    await page.evaluate(input => window.__ousiaProcessArticle(input), { ticket: 'test', url, html });
    const result = await page.evaluate(() => window.result);
    await check(result, page);
    assert.deepEqual(requests, [], 'processor must never fetch page resources');
  } finally { await page.close(); }
}

test('extracts supported formatting, section headings, captions, and absolute links', async () => {
  await extract(article(`<h3>Café 🖋</h3><p>A <b>bold</b>, <i>italic</i> and <u>underlined</u> claim.
    <a href="../source?q=1">Source</a></p><ul><li>First item</li><li>Second item</li></ul>
    <ol start="3"><li>Third item</li><li>Fourth item</li></ol><figure><img src="/tracking" alt="Not understood"><figcaption>A caption.</figcaption></figure>`), async result => {
    assert.equal(result.error, null);
    const extracted = result.article;
    assert.equal(extracted.title, 'An essay');
    assert.match(extracted.markdown, /## Café 🖋/);
    assert.match(extracted.markdown, /\*\*bold\*\*/);
    assert.match(extracted.markdown, /\*italic\*/);
    assert.match(extracted.markdown, /<u>underlined<\/u>/);
    assert.match(extracted.markdown, /https:\/\/example.org\/source\?q=1/);
    assert.match(extracted.markdown, /- First item/);
    assert.match(extracted.markdown, /3\. Third item/);
    assert.match(extracted.markdown, /A caption/);
    assert.doesNotMatch(extracted.markdown, /Not understood|Navigation|## An essay/);
  });
});

test('untrusted markup cannot execute, fetch resources, or create application-action links', async () => {
  await extract(article(`<script>window.compromised=true;fetch('/tracking')</script>
    <p onclick="window.compromised=true">Safe prose. <a href="javascript:alert(1)">Bad</a>
    <a href="ousia:new-document">Internal</a><a href="data:text/html,hi">Data</a></p>
    <img src="${origin}/tracking" onerror="window.compromised=true">
    <iframe src="${origin}/tracking"></iframe><form><input value="secret"></form>`), async (result, page) => {
    assert.equal(result.error, null);
    assert.equal(await page.evaluate(() => window.compromised), undefined);
    assert.doesNotMatch(result.article.markdown, /javascript:|ousia:|data:text|secret|onclick|onerror|iframe|compromised/);
  });
});

test('format normalization is stable through save/reopen and paragraph references', async () => {
  await extract(article('<h2>Subtitle</h2><p>Some **literal** punctuation and <strong>real bold</strong>.</p><ul><li>One</li><li>Two</li></ul>'), async (result, page) => {
    assert.equal(result.error, null);
    const checks = await page.evaluate(async markdown => {
      const { normalizeMarkdownBlocks, markdownToEditorHtml } = await import('/src/draft/markdown.ts');
      const { referencedParagraphIndices } = await import('/src/draft/paragraphReferences.ts');
      const normalized = normalizeMarkdownBlocks(markdown);
      const doc = new DOMParser().parseFromString(markdownToEditorHtml(normalized), 'text/html');
      const blocks = Array.from(doc.body.children).map(n => n.textContent);
      const index = blocks.indexOf('Subtitle');
      const reference = { id: 'r1', documentRevision: 'fixture', targets: [{ paragraphId: `p${index + 1}`, paragraphIndex: index, text: 'Subtitle' }] };
      return { normalized, repeat: normalizeMarkdownBlocks(normalized), index,
        targets: referencedParagraphIndices(blocks, reference),
        afterEdit: referencedParagraphIndices(blocks.map((b,i) => i === index ? 'Changed' : b), reference) };
    }, result.article.markdown);
    assert.equal(checks.normalized, result.article.markdown);
    assert.equal(checks.repeat, checks.normalized);
    assert.deepEqual(checks.targets, [checks.index]); assert.equal(checks.afterEdit, null);
  });
});

test('tables preserve readable text without media', async () => {
  await extract(article('<table><tr><th>Premise</th><th>Conclusion</th></tr><tr><td>One</td><td>Two</td></tr></table>'), result => {
    assert.equal(result.error, null);
    assert.match(result.article.markdown, /Premise \| Conclusion/);
  });
});

test('preserves quotations and code while removing HTML indentation and escaping link delimiters', async () => {
  await extract(article('<blockquote><p>A quoted idea.</p></blockquote><p>First\n    second<br>Third.</p><pre><code>if (a) {\n  b();\n}</code></pre><p><a href="/source_(one)">Source</a></p>'), result => {
    assert.equal(result.error, null);
    assert.match(result.article.markdown, /> A quoted idea\./);
    assert.match(result.article.markdown, /First second\nThird\./);
    assert.match(result.article.markdown, /if \(a\) \{\n  b\(\);\n\}/);
    assert.match(result.article.markdown, /source_%28one%29/);
  });
});

test('empty pages, oversized input, deep markup and invalid URLs fail without whole-page fallback', async () => {
  for (const html of ['<p>Sign in</p>', 'x'.repeat(4_000_001), '<div>'.repeat(220) + prose + '</div>'.repeat(220)]) {
    await extract(html, result => { assert.equal(result.article, null); assert.ok(['import.noArticle','import.resourceLimit'].includes(result.error)); });
  }
  await extract(article(''), result => { assert.equal(result.article, null); assert.equal(result.error, 'import.failed'); }, 'file:///private/file');
});


async function controls({ nativeControls = false, phase = 'browsing', language = 'en' } = {}) {
  const page = await browser.newPage({ viewport: { width: 640, height: 120 } });
  await page.addInitScript(config => {
    window.calls = [];
    window.importState = { ...config, error: null };
    window.__TAURI_INTERNALS__ = { invoke: async (command, args) => {
      window.calls.push({ command, args });
      if (command === 'article_import_state') {
        if (!window.importState) throw 'import.closed';
        return structuredClone(window.importState);
      }
      if (command === 'article_begin_capture') {
        if (window.startError) throw window.startError;
        window.importState.phase = 'capturing';
      }
      if (command === 'article_cancel') window.importState = null;
    } };
  }, { nativeControls, phase, language });
  await page.goto(`${origin}/article-import.html`);
  const presentation = () => page.evaluate(() => window.calls.filter(c => c.command === 'article_toolbar_presentation').at(-1)?.args.presentation);
  await expect.poll(async () => !!(await presentation())).toBe(true);
  const intent = async (name, twice = false) => {
    await page.evaluate(({ nativeControls, name, twice }) => {
      for (let i = 0; i < (twice ? 2 : 1); i++) {
        if (nativeControls) window.dispatchEvent(new CustomEvent('ousia-import-action', { detail: name }));
        else {
          const buttons = document.querySelectorAll('[role="toolbar"] button');
          buttons[name === 'accept' ? 1 : 0]?.click();
        }
      }
    }, { nativeControls, name, twice });
  };
  const count = command => page.evaluate(command => window.calls.filter(c => c.command === command).length, command);
  return { page, presentation, intent, count };
}

test('localized icon controls remain centered with no review UI', async () => {
  for (const [language, cancel, accept] of [
    ['en', 'Cancel', 'Import'], ['de', 'Abbrechen', 'Importieren'],
    ['fr', 'Annuler', 'Importer'], ['es', 'Cancelar', 'Importar'],
  ]) {
    const { page } = await controls({ language });
    try {
      await expect(page.getByRole('button', { name: accept, exact: true })).toBeEnabled();
      await expect(page.getByRole('button', { name: cancel, exact: true })).toBeEnabled();
      assert.deepEqual(await page.getByRole('button').allTextContents(), ['', '']);
      assert.equal(await page.locator('button svg[aria-hidden="true"]').count(), 2);
      assert.equal(await page.locator('header, main, input').count(), 0);
      const bounds = await page.getByRole('button').evaluateAll(buttons => buttons.map(button => {
        const { x, y, width, height } = button.getBoundingClientRect();
        return { x, y, width, height };
      }));
      assert.ok(bounds.every(b => b.width === 36 && b.height === 36 && b.y + b.height === 102));
      assert.ok(Math.abs(bounds[0].x + bounds[1].x + bounds[1].width - 640) < 1);
    } finally { await page.close(); }
  }
});

test('one acceptance starts import; loading and in-flight duplicate clicks do nothing', async () => {
  for (const nativeControls of [false, true]) {
    const { page, presentation, intent, count } = await controls({ nativeControls, phase: 'loading' });
    try {
      await intent('accept', true);
      assert.equal(await count('article_begin_capture'), 0);
      await page.evaluate(() => { window.importState.phase = 'browsing'; });
      await expect.poll(async () => (await presentation()).acceptEnabled).toBe(true);
      await intent('accept', true);
      await expect.poll(() => count('article_begin_capture')).toBe(1);
      await expect.poll(async () => (await presentation()).acceptEnabled).toBe(false);
      await expect.poll(async () => (await presentation()).accept).toBe('Importing…');
      await page.evaluate(() => { window.importState.phase = 'processing'; });
      await intent('accept', true);
      assert.equal(await count('article_begin_capture'), 1);
      assert.equal(await page.locator('header, main, input').count(), 0);
      if (nativeControls) assert.equal(await page.getByRole('button').count(), 0);
      // Production native processing saves and closes; the controller has no second step.
      await page.evaluate(() => { window.importState = null; });
      await expect.poll(() => count('article_import_state')).toBeGreaterThan(2);
      assert.equal(await count('article_save'), 0);
      assert.equal(await count('article_cancel'), 0, 'Success cleanup belongs to native import');
      assert.equal(await page.getByRole('alert').count(), 0);
    } finally { await page.close(); }
  }
});

test('extraction and save failures leave the same accept action retryable', async () => {
  for (const nativeControls of [false, true]) {
    const { page, presentation, intent, count } = await controls({ nativeControls });
    try {
      await page.evaluate(() => { window.startError = 'import.noArticle'; });
      await intent('accept');
      await expect.poll(async () => (await presentation()).error).toContain('No readable article');
      await expect.poll(async () => (await presentation()).acceptEnabled).toBe(true);
      await page.evaluate(() => { window.startError = null; });
      await intent('accept');
      await expect.poll(() => count('article_begin_capture')).toBe(2);
      await expect.poll(async () => (await presentation()).acceptEnabled).toBe(false);
      await page.evaluate(() => { window.importState.phase = 'browsing'; window.importState.error = 'import.saveFailed'; });
      await expect.poll(async () => (await presentation()).error).toContain('could not be saved');
      await expect.poll(async () => (await presentation()).acceptEnabled).toBe(true);
      assert.doesNotMatch((await presentation()).error, /preview|review/i);
      if (!nativeControls) await expect(page.getByRole('alert')).toBeVisible();
      await intent('accept');
      await expect.poll(() => count('article_begin_capture')).toBe(3);
      assert.equal(await count('article_save'), 0);
      assert.equal(await page.locator('header, main, input').count(), 0);
    } finally { await page.close(); }
  }
});

test('cancel works while browsing or extracting, without triggering import', async () => {
  for (const nativeControls of [false, true]) {
    for (const phase of ['browsing', 'capturing', 'processing']) {
      const { page, intent, count } = await controls({ nativeControls, phase });
      try {
        await intent('cancel');
        await expect.poll(() => count('article_cancel')).toBe(1);
        assert.equal(await count('article_begin_capture'), 0);
        assert.equal(await count('article_save'), 0);
      } finally { await page.close(); }
    }
  }
});

test('native event routing accepts intents, not arbitrary command names', async () => {
  const { page, intent, count, presentation } = await controls({ nativeControls: true, language: 'de' });
  try {
    await expect.poll(async () => (await presentation()).accept).toBe('Importieren');
    await page.evaluate(() => {
      for (const detail of ['article_save', 'article_process_result', 'article_begin_capture']) {
        window.dispatchEvent(new CustomEvent('ousia-import-action', { detail }));
      }
    });
    assert.equal(await count('article_begin_capture'), 0);
    assert.equal(await count('article_save'), 0);
    await intent('accept');
    await expect.poll(() => count('article_begin_capture')).toBe(1);
    assert.equal(await page.getByRole('button').count(), 0);
  } finally { await page.close(); }
});
