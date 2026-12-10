// Isolated functional DOM checks; no live documents, inference, or screenshots.
import { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, expect } from '@playwright/test';
import { createServer } from 'vite';

let server, browser, url;
before(async () => {
  server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false }, logLevel: 'error' });
  await server.listen();
  url = `http://127.0.0.1:${server.httpServer.address().port}/tests/selection-toolbar.html`;
  browser = await chromium.launch({ channel: 'chrome', headless: true });
});
after(async () => { await browser?.close(); await server?.close(); });
export const body = page => page.locator('.tiptap');
export const toolbar = page => page.getByRole('toolbar', { name: 'Text formatting' });
export const bold = page => page.getByRole('button', { name: 'Bold', exact: true });
export const removeBold = page => bold(page).and(page.locator('[aria-pressed="true"]'));
export async function fixture(run) {
  const page = await browser.newPage({ viewport: { width: 900, height: 750 } });
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  try {
    await page.goto(url);
    await expect(body(page)).toHaveAttribute('contenteditable', 'true');
    await expect(body(page)).toContainText('Alpha beta gamma.');
    await page.evaluate(() => document.fonts.ready);
    await run(page);
    assert.deepEqual(errors, []);
  } finally { await page.close(); }
}

export async function select(page, from, to, paragraph = 0, endParagraph = paragraph, show = true) {
  await body(page).evaluate((root, { from, to, paragraph, endParagraph }) => {
    const point = (node, offset) => {
      const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT);
      let text;
      while ((text = walker.nextNode())) {
        if (offset <= text.length) return [text, offset];
        offset -= text.length;
      }
      throw new Error('Selection offset outside fixture text.');
    };
    root.focus();
    const blocks = Array.from(root.children).flatMap(child => child.matches('ul, ol')
      ? Array.from(child.querySelectorAll('li > p')) : [child]);
    const range = document.createRange();
    range.setStart(...point(blocks[paragraph], from));
    range.setEnd(...point(blocks[endParagraph], to));
    const selection = document.getSelection();
    selection.removeAllRanges(); selection.addRange(range);
    document.dispatchEvent(new Event('selectionchange'));
  }, { from, to, paragraph, endParagraph });
  if (show && (from !== to || paragraph !== endParagraph)) await expect(toolbar(page)).toBeVisible();
}
export const flush = page => page.evaluate(() => window.__test.flush());
export const saved = page => page.evaluate(() => window.__test.read());
export async function replace(page, content) {
  await page.evaluate(content => window.__test.resetContent(content), content);
  await expect.poll(() => page.evaluate(() => window.__test.renderedContent())).toBe(content);
}
