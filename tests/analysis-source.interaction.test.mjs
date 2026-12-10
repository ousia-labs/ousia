// Functional mock-data checks, not visual QA or live analysis.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { expect } from '@playwright/test';
import { body, fixture, select, flush, saved } from './editor-interaction-helpers.mjs';

test(`desktop: editing during analysis stays enabled and warns against the original source, including undo`, () => fixture(async page => {
  const original = (await saved(page)).content;
  await page.evaluate(() => window.__test.installAnalysis());
  await expect(body(page)).toHaveAttribute('contenteditable', 'true');
  await expect(page.getByRole('note')).toHaveCount(0);
  await select(page, 6, 10);
  await page.keyboard.insertText('changed');
  await expect(page.getByRole('note')).toHaveText('Your document changed. This analysis is based on the earlier version.');
  await expect(page.getByText('The original analysis.', { exact: true })).toHaveCount(1);
  await page.keyboard.press('ControlOrMeta+z');
  assert.equal((await page.evaluate(() => window.__test.readSource())).content, original);
  await expect(page.getByRole('note')).toHaveCount(0);
  await page.keyboard.press('ControlOrMeta+Shift+z');
  await expect(page.getByRole('note')).toHaveCount(1);
  await flush(page);
  assert.ok((await saved(page)).content.startsWith('Alpha changed gamma.'));
  await expect(page.getByRole('note')).toHaveCount(1);
}));

test('desktop: pending title edits warn immediately, cancellation clears the notice, and copy is localized', () => fixture(async page => {
  await page.evaluate(() => window.__test.installAnalysis());
  await page.getByRole('button', { name: 'Edit idea title: Formatting test' }).click();
  // Autosize has an aria-hidden measuring textarea; edit only the actual control.
  const title = page.locator('textarea:not([aria-hidden="true"])');
  await title.fill('A new title');
  await expect(page.getByRole('note')).toHaveCount(1);
  await title.press('Escape');
  await expect(page.getByRole('note')).toHaveCount(0);
  await select(page, 6, 10); await page.keyboard.insertText('anders');
  await page.evaluate(() => window.__test.locale('de'));
  await expect(page.getByRole('note')).toHaveText('Dein Dokument hat sich geändert. Diese Analyse bezieht sich auf die frühere Version.');
  assert.equal((await page.evaluate(() => window.__test.readSource())).title, 'Formatting test');
}));
