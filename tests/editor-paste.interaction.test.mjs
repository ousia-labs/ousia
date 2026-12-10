// Headless paste checks against the actual editor; no live documents or network payloads.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { expect } from '@playwright/test';
import { body, fixture, replace, flush, saved } from './editor-interaction-helpers.mjs';

async function paste(page, html) {
  await replace(page, '');
  await body(page).evaluate((editor, html) => {
    editor.focus();
    window.__pasteExecuted = false;
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/html', html);
    editor.dispatchEvent(new ClipboardEvent('paste', { bubbles: true, cancelable: true, clipboardData }));
  }, html);
}

test('HTML paste preserves supported formatting, lists, links, and headings through save/reopen', () => fixture(async page => {
  await paste(page, '<h2>Section</h2><p><strong>Bold</strong> <em>italic</em> <u>underlined</u> '
    + '<a href="https://example.org/paper">source</a></p><ul><li><p>First point</p></li></ul>');
  const check = async () => {
    await expect(body(page).locator('h2')).toHaveText('Section');
    await expect(body(page).locator('strong')).toHaveText('Bold');
    await expect(body(page).locator('em')).toHaveText('italic');
    await expect(body(page).locator('u')).toHaveText('underlined');
    await expect(body(page).getByRole('link', { name: 'source' })).toHaveAttribute('href', 'https://example.org/paper');
    await expect(body(page).locator('ul li')).toHaveText('First point');
  };
  await check();
  await flush(page);
  const content = (await saved(page)).content;
  await page.reload();
  await check();
  assert.equal((await saved(page)).content, content);
}));

test('untrusted HTML paste cannot retain executable markup or script links', () => fixture(async page => {
  await paste(page, '<p onclick="window.__pasteExecuted=true">Safe text '
    + '<a href="javascript:window.__pasteExecuted=true">unsafe link</a></p>'
    + '<script>window.__pasteExecuted=true</script>'
    + '<svg onload="window.__pasteExecuted=true"></svg>'
    + '<img src="data:," onerror="window.__pasteExecuted=true">');
  await expect(body(page)).toContainText('Safe text unsafe link');
  await expect(body(page).locator('script, svg, img, iframe, [onclick], [onerror], [onload], a[href^="javascript:"]')).toHaveCount(0);
  await body(page).getByText('Safe text unsafe link', { exact: true }).click();
  assert.equal(await page.evaluate(() => window.__pasteExecuted), false);
  await flush(page);
  assert.doesNotMatch((await saved(page)).content, /javascript:|__pasteExecuted|<script|onerror=/);
}));

test('clipboard context cannot inject executable wrapper attributes', () => fixture(async page => {
  // GHSA-c8x8-7fp4-3x9w: data-pm-slice context must be validated before rebuilding nodes.
  const context = JSON.stringify(['blockquote', { onclick: 'window.__pasteExecuted=true' }]);
  await paste(page, `<p data-pm-slice='0 0 ${context}'>Clipboard content</p>`);
  await expect(body(page)).toHaveText('Clipboard content');
  // The valid wrapper can survive; its unrecognized attributes must not.
  await expect(body(page).locator('[onclick]')).toHaveCount(0);
  await body(page).click();
  assert.equal(await page.evaluate(() => window.__pasteExecuted), false);
  await flush(page);
  assert.doesNotMatch((await saved(page)).content, /onclick|__pasteExecuted/);
}));
