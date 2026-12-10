// Functional DOM checks for the Streamdown integration; no external browsing or screenshots.
import { after, before, test } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, expect } from '@playwright/test';
import { createServer } from 'vite';

let server, browser, url;
before(async () => {
  server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false }, logLevel: 'error' });
  await server.listen();
  url = `http://127.0.0.1:${server.httpServer.address().port}/tests/message-rendering.html`;
  browser = await chromium.launch({ channel: 'chrome', headless: true });
});
after(async () => { await browser?.close(); await server?.close(); });

async function fixture(run) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  try {
    await page.goto(url);
    await expect(page.locator('main')).toHaveText('Ready.');
    await run(page);
    assert.deepEqual(errors, []);
  } finally { await page.close(); }
}
const show = (page, message) => page.evaluate(message => window.__message.show(message), message);

test('messages preserve Markdown formatting, lists, tables, code, and source links', () => fixture(async page => {
  await show(page, { text: '**Claim** and *qualification*.\n\n- One\n- Two\n\n'
    + '| Premise | Evidence |\n| --- | --- |\n| A | B |\n\n`literal <text>`\n\n'
    + '[Source](https://example.org/paper)' });
  const root = page.locator('main');
  await expect(root.locator('[data-streamdown="strong"]')).toHaveText('Claim');
  await expect(root.locator('[data-streamdown="strong"]')).toHaveCSS('font-weight', '600');
  await expect(root.locator('em')).toHaveText('qualification');
  await expect(root.locator('ul li')).toHaveText(['One', 'Two']);
  await expect(root.locator('table tbody td')).toHaveText(['A', 'B']);
  await expect(root.locator('code')).toHaveText('literal <text>');
  // Streamdown's existing link-safety control confirms before opening a page.
  await page.evaluate(() => {
    window.open = (...args) => { window.__openedLink = args; return null; };
  });
  await root.getByRole('button', { name: 'Source', exact: true }).click();
  const confirmation = page.locator('[data-streamdown="link-safety-modal"]');
  await expect(confirmation).toContainText('https://example.org/paper');
  await confirmation.getByRole('button', { name: 'Open link', exact: true }).click();
  assert.deepEqual(await page.evaluate(() => window.__openedLink.slice(0, 2)), ['https://example.org/paper', '_blank']);
}));

test('animated responses finish once and activate their paragraph references', () => fixture(async page => {
  await show(page, { text: 'Consider [this paragraph](ousia-ref:p1). **A careful conclusion.**', animate: true,
    references: [{ id: 'p1', targets: [{ paragraphIndex: 0, text: 'Original paragraph.' }] }] });
  await expect.poll(() => page.evaluate(() => window.__message.completed)).toBe(1);
  assert.equal(await page.evaluate(() => window.__message.started), 1);
  await expect(page.locator('main [data-streamdown="strong"]')).toHaveText('A careful conclusion.');
  const reference = page.locator('[data-paragraph-reference="p1"]');
  await expect(reference).toHaveText('this paragraph');
  await expect(reference).not.toHaveAttribute('aria-disabled', 'true');
  await reference.click();
  assert.deepEqual(await page.evaluate(() => window.__message.followed), ['p1']);
}));

test('message HTML cannot execute scripts or forge an unregistered paragraph link', () => fixture(async page => {
  await page.evaluate(() => { window.__messageExecuted = false; });
  await show(page, { text: 'Safe response.\n\n<script>window.__messageExecuted=true</script>\n\n'
    + '<span onclick="window.__messageExecuted=true">Click text</span>\n\n'
    + '<ousia-ref data-id="unknown">Unregistered reference</ousia-ref>' });
  await expect(page.locator('main')).toContainText('Safe response.');
  await expect(page.locator('main script, main [onclick], main [data-paragraph-reference]')).toHaveCount(0);
  await page.getByText('Click text', { exact: true }).click();
  assert.equal(await page.evaluate(() => window.__messageExecuted), false);
  assert.deepEqual(await page.evaluate(() => window.__message.followed), []);
}));
