// Functional checks against the real editor with mock state; no visual QA or live data.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { expect } from '@playwright/test';
import { body, fixture, select, flush, saved, replace } from './editor-interaction-helpers.mjs';

const reference = (...targets) => ({ id: 'r1', documentRevision: 'source',
  targets: targets.map(([index, text]) => ({ paragraphIndex: index, paragraphId: `p${index + 1}`, text })) });
const target = reference([0, 'Alpha beta gamma.']);
const install = (page, proposal) => page.evaluate(proposal => window.__test.installReview(proposal), proposal);
const rewrite = { edits: [{ kind: 'replace', paragraphId: 'p1',
  expected: 'Alpha beta gamma.', replacement: 'A clearer opening.' }] };
const preview = page => body(page).locator('[data-revision-source-index="0"]');
const highlighted = page => preview(page).locator('[data-revision-text].paragraph-reference-highlight');
async function reveal(page, link = target) {
  return page.evaluate(link => {
    const original = HTMLElement.prototype.scrollIntoView;
    let scrolled = null;
    HTMLElement.prototype.scrollIntoView = function () {
      scrolled = { source: this.dataset.revisionSourceIndex ?? null,
        block: this.dataset.feedbackBlockIndex ?? null, connected: this.isConnected,
        visible: this.getClientRects().length > 0 };
    };
    try { return { resolved: window.__test.revealReference(link), scrolled }; }
    finally { HTMLElement.prototype.scrollIntoView = original; }
  }, link);
}

test('rewrite references reveal the visible preview without changing source, selection, or comparison', () => fixture(async page => {
  const original = await saved(page);
  await select(page, 0, 0, 2, 2, false);
  // Compare the DOM selection in-page rather than serializing the node.
  await page.evaluate(() => window.__selection = { node: document.getSelection().anchorNode,
    offset: document.getSelection().anchorOffset });
  await install(page, rewrite);
  await expect(preview(page)).toContainText('A clearer opening.');
  await expect(body(page).locator('[data-feedback-block-index="0"]')).toBeHidden();
  assert.deepEqual(await reveal(page), { resolved: true,
    scrolled: { source: '0', block: null, connected: true, visible: true } });
  await expect(highlighted(page)).toHaveText('A clearer opening.');
  assert.equal(await page.evaluate(() => document.getSelection().anchorNode === window.__selection.node
    && document.getSelection().anchorOffset === window.__selection.offset), true);
  await flush(page);
  assert.deepEqual(await saved(page), original);
  assert.equal(await page.evaluate(() => window.__test.saves.length), 0);
  // Clearing the highlight must not swallow the comparison button's click.
  await preview(page).getByRole('button', { name: 'Before', exact: true }).click();
  await expect(preview(page).locator('[data-revision-text]')).toHaveText('Alpha beta gamma.');
  await expect(highlighted(page)).toHaveCount(0);
  assert.equal((await reveal(page)).scrolled.source, '0');
  await expect(highlighted(page)).toHaveText('Alpha beta gamma.');
  await preview(page).getByRole('button', { name: 'Proposed', exact: true }).click();
  await expect(preview(page).locator('[data-revision-text]')).toHaveText('A clearer opening.');
}));

test('rejecting a highlighted rewrite restores ordinary paragraph navigation; keeping it invalidates the old text', () => fixture(async page => {
  await install(page, rewrite);
  await expect(preview(page)).toHaveCount(1);
  await reveal(page);
  await preview(page).getByRole('button', { name: 'Reject', exact: true }).click();
  await expect(preview(page)).toHaveCount(0);
  assert.deepEqual(await reveal(page), { resolved: true,
    scrolled: { source: null, block: '0', connected: true, visible: true } });
  const before = await saved(page);
  await install(page, { ...rewrite, after: { ...before,
    content: before.content.replace('Alpha beta gamma.', 'A clearer opening.'), revision: 'accepted' } });
  await expect(preview(page)).toHaveCount(1);
  await reveal(page);
  await preview(page).getByRole('button', { name: 'Keep changes', exact: true }).click();
  await expect(preview(page)).toHaveCount(0);
  await expect(body(page).locator('[data-feedback-block-index="0"]')).toHaveText('A clearer opening.');
  assert.deepEqual(await reveal(page), { resolved: false, scrolled: null });
}));

test('moves reveal their current preview and ranges highlight both previews and unchanged paragraphs', () => fixture(async page => {
  await install(page, { moves: [{ paragraphId: 'p1', expected: 'Alpha beta gamma.',
    targetParagraphId: 'p3', targetExpected: 'Extra paragraph 1.', placement: 'after' }] });
  await expect(preview(page)).toHaveCount(1);
  assert.equal((await reveal(page, reference([0, 'Alpha beta gamma.'], [1, 'Delta epsilon zeta.']))).scrolled.source, '0');
  await expect(highlighted(page)).toHaveText('Alpha beta gamma.');
  await expect(body(page).locator('[data-feedback-block-index="1"]')).toHaveClass(/paragraph-reference-highlight/);
  await preview(page).getByRole('button', { name: 'Before', exact: true }).click();
  assert.equal((await reveal(page)).scrolled.source, '0');
  await expect(highlighted(page)).toBeVisible();
  await page.getByRole('textbox', { name: 'Outside editor' }).click();
  await expect(body(page).locator('.paragraph-reference-highlight')).toHaveCount(0);
}));

for (const kind of ['insert_before', 'insert_after']) test(`${kind} never redirects a reference to the inserted suggestion`, () => fixture(async page => {
  await install(page, { edits: [{ ...rewrite.edits[0], kind }] });
  await expect(body(page).locator('.revision-preview')).toHaveCount(1);
  assert.deepEqual(await reveal(page), { resolved: true,
    scrolled: { source: null, block: '0', connected: true, visible: true } });
  await expect(body(page).locator('.revision-preview .paragraph-reference-highlight')).toHaveCount(0);
  await expect(body(page).locator('[data-feedback-block-index="0"]')).toHaveClass(/paragraph-reference-highlight/);
}));

for (const original of ['## **Alpha** beta gamma.', '- **Alpha** beta gamma.\n- Delta epsilon zeta.']) {
  test(`formatted source resolves while its rewrite is present: ${original.split('\n')[0]}`, () => fixture(async page => {
    await replace(page, `${original}\n\nTail.`);
    await install(page, { edits: [{ ...rewrite.edits[0], expected: original }] });
    await expect(preview(page)).toHaveCount(1);
    assert.equal((await reveal(page, reference([0, original]))).scrolled.source, '0');
    await expect(highlighted(page)).toHaveText('A clearer opening.');
    const tailIndex = original.startsWith('-') ? 3 : 2;
    await select(page, 4, 4, tailIndex, tailIndex, false);
    await page.keyboard.insertText(' Changed.');
    await expect(body(page).locator('.paragraph-reference-highlight')).toHaveCount(0);
  }));
}

test('preview aliases follow the resolved block when the original paragraph moved before review', () => fixture(async page => {
  const before = await saved(page);
  await replace(page, `An inserted paragraph.\n\n${before.content}`);
  await install(page, { ...rewrite, before });
  const movedPreview = body(page).locator('[data-revision-source-index="1"]');
  await expect(movedPreview).toContainText('A clearer opening.');
  assert.equal((await reveal(page)).scrolled.source, '1');
  await expect(movedPreview.locator('.paragraph-reference-highlight')).toHaveCount(1);
}));
