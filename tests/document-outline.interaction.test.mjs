// Isolated functional checks with mock documents; no screenshots or inference.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { expect } from '@playwright/test';
import { body, fixture, flush, saved, replace, select } from './editor-interaction-helpers.mjs';

const toggle = page => page.locator('.document-outline-toggle');
const outline = page => page.getByRole('navigation', { name: 'Document outline', exact: true });
const separator = page => page.getByRole('separator', { name: 'Document outline', exact: true });
const storageKey = 'ousia:outline-collapsed';

test('outline toggle appears for nonempty subtitles and preserves the choice when they return', () => fixture(async page => {
  await expect(toggle(page)).toHaveCount(0);
  await replace(page, '##');
  await expect(toggle(page)).toHaveCount(0);
  await replace(page, '## A section\n\nBody.');
  await expect(toggle(page)).toHaveAccessibleName('Hide outline');
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'true');
  const before = await saved(page);
  await toggle(page).focus();
  await page.keyboard.press('Enter');
  await expect(toggle(page)).toBeFocused();
  await expect(toggle(page)).toHaveAccessibleName('Show outline');
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
  await expect(outline(page)).toHaveCount(0);
  await expect(page.locator('.document-outline-root')).toHaveCount(0);
  await expect(separator(page)).toHaveCount(0);
  const controls = await toggle(page).getAttribute('aria-controls');
  assert.equal(await page.evaluate(id => document.getElementById(id)?.hidden, controls), true);
  await flush(page);
  assert.deepEqual(await saved(page), before);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);

  await replace(page, 'Body without a subtitle.');
  await expect(toggle(page)).toHaveCount(0);
  await replace(page, '## A section again\n\nBody.');
  await expect(toggle(page)).toHaveAccessibleName('Show outline');
  await expect(outline(page)).toHaveCount(0);
  await toggle(page).focus();
  await page.keyboard.press('Space');
  await expect(outline(page)).toBeVisible();
  await expect(separator(page)).toBeVisible();
  await expect(toggle(page)).toHaveAccessibleName('Hide outline');
  await expect.poll(() => page.locator('.draft-editor-surface').evaluate(surface =>
    surface.getAnimations().length)).toBe(0);
  await page.getByLabel('Outside editor').focus();
  await page.mouse.move(0, 0);
  await toggle(page).hover();
  await expect(page.getByRole('tooltip', { name: 'Hide outline', exact: true })).toBeVisible();
}));

test('outline choices survive document switching, unmounting and reload without changing drafts', () => fixture(async page => {
  await replace(page, '## A section\n\nBody.');
  await toggle(page).click();
  await page.evaluate(() => window.__test.switchDocument('b'));
  await expect(body(page)).toHaveText('An untouched document.');
  await expect(toggle(page)).toHaveCount(0);
  await replace(page, '## B section\n\nAnother body.');
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'true');
  await page.evaluate(() => window.__test.switchDocument('a'));
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
  await page.evaluate(() => window.__test.unmount());
  await page.reload();
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
  await expect(outline(page)).toHaveCount(0);
  await toggle(page).click();
  await page.reload();
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'true');
  await flush(page);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);
}));

test('outline collapse retains width, caret, navigation and read-only access', () => fixture(async page => {
  await replace(page, '## A section\n\nBody.');
  await separator(page).focus();
  await page.keyboard.press('End');
  await expect(separator(page)).toHaveAttribute('aria-valuenow', '200');
  await select(page, 2, 2, 1, 1, false);
  const selection = () => page.evaluate(() => {
    const selection = document.getSelection();
    return { text: selection.anchorNode?.textContent, offset: selection.anchorOffset };
  });
  const caret = await selection();
  const position = await toggle(page).boundingBox();
  await toggle(page).click();
  await expect.poll(() => page.locator('.draft-editor-surface').evaluate(surface =>
    parseFloat(getComputedStyle(surface).gridTemplateColumns))).toBe(64);
  assert.deepEqual(await selection(), caret);
  const collapsedPosition = await toggle(page).boundingBox();
  assert.equal(collapsedPosition.x, position.x);
  assert.equal(collapsedPosition.y, position.y);
  await page.evaluate(() => window.__test.lock(true));
  await toggle(page).click();
  await expect(separator(page)).toHaveAttribute('aria-valuenow', '200');
  await outline(page).getByRole('button', { name: 'A section', exact: true }).click();
  assert.deepEqual(await selection(), caret);
  await flush(page);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);
}));

test('outline resizing uses a divider without a focus box and still supports the keyboard', () => fixture(async page => {
  await replace(page, '## A section\n\nBody.');
  await select(page, 2, 2, 1, 1, false);
  const handle = separator(page);
  const box = await handle.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await expect(handle).toBeFocused();
  await expect(handle).toHaveCSS('outline-style', 'none');
  await expect(handle).toHaveCSS('box-shadow', 'none');
  await page.mouse.move(box.x + box.width / 2 + 36, box.y + box.height / 2, { steps: 3 });
  await expect.poll(async () => Number(await handle.getAttribute('aria-valuenow'))).toBeGreaterThan(100);
  await page.mouse.up();
  await expect(handle).toHaveCSS('outline-style', 'none');
  await page.keyboard.press('Home');
  await expect(handle).toHaveAttribute('aria-valuenow', '100');
  await page.keyboard.press('End');
  await expect(handle).toHaveAttribute('aria-valuenow', '200');
  assert.deepEqual(await handle.evaluate(node => {
    const divider = getComputedStyle(node, '::after');
    return { width: divider.width, opacity: divider.opacity };
  }), { width: '2px', opacity: '1' });
  await flush(page);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);
}));

test('outline preferences tolerate invalid saved values and failed storage writes', () => fixture(async page => {
  await replace(page, '## A section\n\nBody.');
  for (const value of ['not json', 'null', '[]', '{"a":"true"}']) {
    await page.evaluate(({ key, value }) => localStorage.setItem(key, value), { key: storageKey, value });
    await page.reload();
    await expect(toggle(page)).toHaveAttribute('aria-expanded', 'true');
  }
  await page.evaluate(key => {
    const original = Storage.prototype.setItem;
    Storage.prototype.setItem = function (name, value) {
      if (name === key) throw new DOMException('Storage full', 'QuotaExceededError');
      return original.call(this, name, value);
    };
  }, storageKey);
  await toggle(page).click();
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
  await page.evaluate(() => window.__test.switchDocument('b'));
  await expect(body(page)).toHaveText('An untouched document.');
  await page.evaluate(() => window.__test.switchDocument('a'));
  await expect(toggle(page)).toHaveAttribute('aria-expanded', 'false');
}));
