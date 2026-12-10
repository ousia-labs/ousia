// Functional mock-data checks only; no screenshots or live documents.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { expect } from '@playwright/test';
import { body, toolbar, fixture, select, flush, saved, replace } from './editor-interaction-helpers.mjs';

const button = (page, label) => toolbar(page).getByRole('button', { name: label, exact: true });
for (const [label, tag, source] of [
  ['Bullet list', 'ul', '- Alpha beta gamma.\n- Delta epsilon zeta.'],
  ['Numbered list', 'ol', '1. Alpha beta gamma.\n2. Delta epsilon zeta.'],
]) test(`desktop: ${label} acts on selected paragraphs, undoes/redoes, saves/reopens, and toggles off`, () => fixture(async page => {
  const plain = 'Alpha beta gamma.\n\nDelta epsilon zeta.\n\nTail.';
  await replace(page, plain);
  await select(page, 6, 7, 0, 1);
  await expect(button(page, label)).toHaveAttribute('aria-pressed', 'false');
  await button(page, label).click();
  await expect(toolbar(page)).toHaveCount(0);
  assert.equal(await page.evaluate(() => document.getSelection().isCollapsed), true);
  await expect(body(page).locator(`${tag} > li > p`)).toHaveText(['Alpha beta gamma.', 'Delta epsilon zeta.']);
  await expect(body(page).locator(':scope > p')).toHaveText('Tail.');
  await expect(body(page).locator(tag)).toHaveCSS('list-style-type', tag === 'ul' ? 'disc' : 'decimal');
  await page.keyboard.press('ControlOrMeta+z');
  await expect(body(page).locator(tag)).toHaveCount(0);
  await page.keyboard.press('ControlOrMeta+Shift+z');
  await expect(body(page).locator(tag)).toHaveCount(1);
  await flush(page);
  assert.equal((await saved(page)).content, `${source}\n\nTail.`);
  await page.reload();
  await expect(body(page).locator(`${tag} > li`)).toHaveCount(2);
  await select(page, 1, 7, 0, 1);
  await expect(button(page, label)).toHaveAttribute('aria-pressed', 'true');
  await button(page, label).click();
  await expect(toolbar(page)).toHaveCount(0);
  await expect(body(page).locator('ul, ol')).toHaveCount(0);
  await flush(page);
  assert.equal((await saved(page)).content, plain);
}));

test(`desktop: list types switch without losing text, marks, links, or the other blocks`, () => fixture(async page => {
  await replace(page, '**Alpha** [beta](https://example.com) gamma.\n\n<u>Delta</u> *epsilon* zeta.\n\nTail.');
  await select(page, 6, 7, 0, 1);
  await button(page, 'Bullet list').click();
  await select(page, 0, 7, 0, 1);
  await expect(button(page, 'Bullet list')).toHaveAttribute('aria-pressed', 'true');
  await expect(button(page, 'Numbered list')).toHaveAttribute('aria-pressed', 'false');
  await button(page, 'Numbered list').click();
  await expect(body(page).locator('ul')).toHaveCount(0);
  await expect(body(page).locator('ol > li')).toHaveCount(2);
  await expect(body(page).locator('strong')).toHaveText('Alpha');
  await expect(body(page).locator('u')).toHaveText('Delta');
  await expect(body(page).locator('em')).toHaveText('epsilon');
  await expect(body(page).locator('a')).toHaveAttribute('href', 'https://example.com');
  await select(page, 6, 10);
  await button(page, 'Bold').click();
  await flush(page);
  assert.equal((await saved(page)).content,
    '1. **Alpha** [**beta**](https://example.com) gamma.\n2. <u>Delta</u> *epsilon* zeta.\n\nTail.');
  await page.reload();
  await expect(body(page).locator('ol > li')).toHaveCount(2);
  await expect(body(page).locator('a strong')).toHaveText('beta');
}));

test(`desktop: native list shortcuts and Enter split list items while keeping the popup dismissed`, () => fixture(async page => {
  await replace(page, 'Alpha beta gamma.\n\nTail.');
  await select(page, 6, 10);
  await page.keyboard.press('ControlOrMeta+Shift+8');
  await expect(body(page).locator('ul > li')).toHaveCount(1);
  await select(page, 17, 17, 0, 0, false);
  await page.keyboard.press('Enter');
  await page.keyboard.insertText('New item.');
  await expect(body(page).locator('ul > li > p')).toHaveText(['Alpha beta gamma.', 'New item.']);
  await expect(toolbar(page)).toHaveCount(0);
  await select(page, 0, 3, 1);
  await page.keyboard.press('ControlOrMeta+Shift+7');
  await expect(body(page).locator('ol > li')).toHaveCount(2);
  await flush(page);
  assert.equal((await saved(page)).content, '1. Alpha beta gamma.\n2. New item.\n\nTail.');
}));

test(`desktop: lists stay unavailable read-only and never leak to another document`, () => fixture(async page => {
  await select(page, 6, 10);
  await button(page, 'Bullet list').click();
  await flush(page);
  await page.evaluate(() => window.__test.lock(true));
  await expect(body(page)).toHaveAttribute('contenteditable', 'false');
  await select(page, 0, 5, 0, 0, false);
  await expect(toolbar(page)).toHaveCount(0);
  await page.evaluate(() => window.__test.lock(false));
  await page.evaluate(() => window.__test.switchDocument('b'));
  await expect(body(page)).toHaveText('An untouched document.');
  await expect(body(page).locator('ul, ol')).toHaveCount(0);
  await select(page, 3, 12);
  await button(page, 'Numbered list').click();
  await flush(page);
  assert.ok(await page.evaluate(() => window.__test.read('a').content.startsWith('- Alpha')));
  assert.equal(await page.evaluate(() => window.__test.read('b').content), '1. An untouched document.');
}));

test('lists round-trip starts, nesting, hard breaks and multiple item paragraphs as one source block', () => fixture(async page => {
  const result = await page.evaluate(() => window.__test.roundTrip(
    '<ol start="3"><li><p><strong>First</strong><br>Line.</p><ul><li><p><u>Nested</u></p></li></ul></li>'
    + '<li><p>Second</p><p>More detail.</p></li></ol><p>Tail.</p>'));
  assert.equal(result.markdown.split('\n\n').length, 2);
  assert.ok(result.markdown.startsWith('3. **First**\n   Line.'));
  assert.ok(result.markdown.includes('   - <u>Nested</u>'));
  assert.ok(result.html.includes('<ol start="3">'));
  assert.ok(result.html.includes('<ul><li><p><u>Nested</u></p></li></ul>'));
  assert.ok(result.html.includes('<p>Second</p><p>More detail.</p>'));
  assert.equal(result.normalized, result.markdown);
}));

test('literal list-like paragraphs stay literal and list content cannot render unsafe HTML', () => fixture(async page => {
  const result = await page.evaluate(() => window.__test.roundTrip('<p>- Literal</p><p>1. Literal</p><p>+ Literal</p>'));
  assert.equal(result.markdown, '\\- Literal\n\n1\\. Literal\n\n\\+ Literal');
  assert.equal(result.html, '<p>- Literal</p><p>1. Literal</p><p>+ Literal</p>');
  await page.evaluate(() => window.__test.resetContent('- [x] Keep this text\n- [ ] And this one'));
  await expect(body(page).locator('ul > li > p')).toHaveText(['[x] Keep this text', '[ ] And this one']);
  await page.evaluate(() => window.__test.resetContent('- <img src=x onerror=alert(1)>\n- [unsafe](javascript:alert(1))'));
  await expect(body(page).locator('ul > li')).toHaveCount(2);
  await expect(body(page).locator('img, script, a')).toHaveCount(0);
  await expect(body(page)).toContainText('<img src=x onerror=alert(1)>');
}));
