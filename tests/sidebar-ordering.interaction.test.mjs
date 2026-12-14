import { after, before, test } from 'node:test';
import assert from 'node:assert/strict';
import { chromium, expect } from '@playwright/test';
import { createServer } from 'vite';

let server;
let browser;
let url;
before(async () => {
  server = await createServer({ server: { port: 0, host: '127.0.0.1', strictPort: false }, logLevel: 'error' });
  await server.listen();
  url = `http://127.0.0.1:${server.httpServer.address().port}/tests/sidebar-ordering.html`;
  browser = await chromium.launch({ channel: 'chrome', headless: true });
});
after(async () => { await browser?.close(); await server?.close(); });

async function fixture(run) {
  const page = await browser.newPage({ viewport: { width: 800, height: 650 } });
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  try {
    await page.goto(url);
    await expect(page.locator('aside [data-sort-label]').first()).toHaveAttribute('aria-grabbed', 'false');
    await page.evaluate(async () => { await document.fonts.ready; });
    await run(page);
    assert.deepEqual(errors, []);
  } finally { await page.close(); }
}

const row = (page, id) => page.locator(`aside [data-sort-row="${id}"]:not([data-dnd-placeholder] *)`);
const label = (page, id) => row(page, id).locator('[data-sort-label]');
const state = page => page.evaluate(() => ({ saves: window.__test.saves, selected: window.__test.selected,
  actions: window.__test.actions, refreshes: window.__test.refreshes }));
const ids = page => page.locator('aside ul.space-y-0\\.5 > li').evaluateAll(items => items.map(item => item.dataset.sortItem));
const branches = (page, parent) => page.locator(`aside [data-sort-item="${parent}"]:not([data-dnd-placeholder]) > ul > li:not([data-dnd-placeholder])`)
  .evaluateAll(items => items.map(item => item.dataset.sortItem));
const expansion = (page, id) => row(page, id).locator('button[aria-expanded]:not([aria-haspopup])');
async function expand(page, id) {
  const control = expansion(page, id);
  if (await control.getAttribute('aria-expanded') === 'false') await control.click();
}
async function collapse(page, id) {
  const control = expansion(page, id);
  if (await control.getAttribute('aria-expanded') === 'true') await control.click();
}
async function press(page, id, blank = false) {
  const box = await (blank ? row(page, id) : label(page, id)).boundingBox();
  const point = { x: box.x + (blank ? 2 : box.width / 2), y: box.y + box.height / 2 };
  await page.mouse.move(point.x, point.y);
  await page.mouse.down();
  return point;
}
async function pickUp(page, id, blank = false) {
  const point = await press(page, id, blank);
  await page.mouse.move(point.x + 1, point.y);
  await expect(label(page, id)).toHaveAttribute('aria-grabbed', 'true');
  return point;
}
async function moveOver(page, id) {
  const box = await row(page, id).boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 12 });
  await page.waitForTimeout(350);
}
async function drop(page) {
  await page.mouse.up();
  await page.waitForTimeout(400); // Includes dnd-kit's drop transition.
}

async function trackSourceVisibility(page, id) {
  await page.evaluate(id => {
    const trace = { phase: 'pickup', samples: [], frame: 0 };
    const sample = () => {
      const source = document.querySelector(`[data-sort-item="${id}"]:not([data-dnd-placeholder])`);
      const style = source && getComputedStyle(source);
      trace.samples.push({ phase: trace.phase, connected: !!source?.isConnected,
        opacity: style ? Number(style.opacity) : 0,
        visibility: style?.visibility, display: style?.display,
        animation: style?.animationName });
      trace.frame = requestAnimationFrame(sample);
    };
    window.__test.visibilityTrace = trace;
    trace.frame = requestAnimationFrame(sample);
  }, id);
}
const visibilityPhase = (page, phase) => page.evaluate(phase => { window.__test.visibilityTrace.phase = phase; }, phase);
async function assertSourceStayedVisible(page) {
  const samples = await page.evaluate(() => {
    const trace = window.__test.visibilityTrace;
    cancelAnimationFrame(trace.frame);
    return trace.samples;
  });
  for (const phase of ['move', 'drop', 'saved']) assert.ok(samples.some(sample => sample.phase === phase), `No ${phase} frames sampled.`);
  const hidden = samples.filter(sample => !sample.connected || sample.opacity < 0.99
    || sample.visibility !== 'visible' || sample.display === 'none');
  assert.equal(hidden.length, 0, `The source faded or disappeared: ${JSON.stringify({
    phases: [...new Set(hidden.map(sample => sample.phase))], samples: hidden.slice(0, 3),
  })}`);
}

test('only an empty workspace pulses the new document icon in both sidebar layouts', async () => {
  const page = await browser.newPage({ reducedMotion: 'no-preference', locale: 'en-US' });
  page.setDefaultTimeout(10000);
  page.setDefaultNavigationTimeout(30000);
  try {
    await page.route('https://**', route => route.abort());
    await page.addInitScript(() => {
      let firstLoad = true;
      const documents = [];
      window.isTauri = true;
      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
      window.__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        async invoke(command, args) {
          if (command === 'initialize_application_language') return { language: 'en' };
          if (command === 'list_documents') {
            if (!firstLoad) return documents;
            firstLoad = false;
            return new Promise((_, reject) => { window.failLoad = () => reject(new Error('Load failed')); });
          }
          if (command === 'create_document') {
            const { id, title } = args.payload;
            documents.push({ id, title, draftNumber: 1, activeBranchId: id, branches: [{ id, parentId: null }] });
            return 1;
          }
          if (command === 'load_document_revision') return { title: '', revision: '1', content: '' };
          return null;
        },
      };
    });
    await page.goto(new URL('/', url).href);
    const add = page.getByRole('button', { name: 'New document', exact: true });
    const plus = add.locator('svg');
    await expect(page.getByText('Loading documents...')).toHaveCount(1);
    await expect(plus).toHaveCSS('animation-name', 'none');
    await page.evaluate(() => window.failLoad());
    await expect(page.getByText(/Load failed/)).toHaveCount(1);
    await expect(plus).toHaveCSS('animation-name', 'none');
    await page.getByRole('button', { name: 'Retry' }).click();
    await expect(plus).toHaveCSS('animation-name', 'new-document-pulse');
    await expect(plus).toHaveCSS('animation-duration', '2s');
    await expect(page.locator('.draft-sidebar-scroll-area')).toHaveText('');
    await expect(page.locator('.empty-workspace-ring')).toHaveCSS('animation-name', 'none');
    await add.hover();
    await expect(plus).toHaveCSS('animation-play-state', 'paused');
    await page.mouse.move(0, 0);
    await expect(plus).toHaveCSS('animation-play-state', 'running');
    await page.getByRole('button', { name: 'Settings' }).press('Tab');
    await expect(add).toBeFocused();
    await expect(plus).toHaveCSS('animation-play-state', 'paused');
    await page.getByRole('button', { name: 'Hide sidebar' }).click();
    await expect(page.getByRole('button', { name: 'Show sidebar' })).toHaveCount(1);
    await expect(plus).toHaveCSS('animation-name', 'new-document-pulse');
    await expect(plus).toHaveCSS('animation-play-state', 'running');
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await expect(plus).toHaveCSS('animation-name', 'none');
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await add.click();
    await page.getByRole('button', { name: 'Create document' }).click();
    await expect(page.locator('.empty-workspace-ring')).toHaveCount(0);
    await expect(plus).toHaveCSS('animation-name', 'none');
  } finally { await page.close(); }
});

test('stationary clicks open; pressing shows grabbing immediately without changing the hover cursor', () => fixture(async page => {
  await label(page, 'b').hover();
  assert.equal(await label(page, 'b').evaluate(el => getComputedStyle(el).cursor), 'default');
  await press(page, 'b');
  assert.equal(await label(page, 'b').getAttribute('aria-grabbed'), 'false');
  assert.equal(await label(page, 'b').evaluate(el => getComputedStyle(el).cursor), 'grabbing');
  await page.mouse.up();
  assert.deepEqual((await state(page)).selected, ['b']);
  assert.deepEqual((await state(page)).saves, []);
  assert.equal(await label(page, 'b').evaluate(el => getComputedStyle(el).cursor), 'default');
  await press(page, 'c');
  await page.waitForTimeout(350);
  assert.equal(await label(page, 'c').getAttribute('aria-grabbed'), 'false');
  await page.mouse.up();
  assert.deepEqual((await state(page)).selected, ['b', 'c']);
}));

test('the first pointer movement starts dragging with no hold timer or distance threshold', () => fixture(async page => {
  const point = await press(page, 'a');
  await page.mouse.move(point.x + 1, point.y);
  // Allow feedback initialization, but never the removed 250 ms hold timer.
  await expect(label(page, 'a')).toHaveAttribute('aria-grabbed', 'true', { timeout: 200 });
  await moveOver(page, 'b');
  await drop(page);
  assert.deepEqual(await ids(page), ['b', 'a', 'c']);
  assert.deepEqual((await state(page)).selected, []);
}));

test('label dragging moves the whole idea group and saves once without opening', () => fixture(async page => {
  await expand(page, 'a');
  await expand(page, 'b');
  await pickUp(page, 'a');
  assert.equal(await label(page, 'a').evaluate(el => getComputedStyle(el).cursor), 'grabbing');
  assert.deepEqual(await branches(page, 'a'), ['a1', 'a2']);
  await moveOver(page, 'b');
  assert.deepEqual((await state(page)).saves, []);
  await drop(page);
  await expect.poll(() => ids(page)).toEqual(['b', 'a', 'c']);
  assert.deepEqual(await branches(page, 'a'), ['a1', 'a2']);
  assert.deepEqual((await state(page)).saves, [{ ids: ['b', 'a', 'c'], parentId: null }]);
  assert.deepEqual((await state(page)).selected, []);
  assert.equal(await label(page, 'a').evaluate(el => getComputedStyle(el).cursor), 'default');
}));

test('blank row space activates the same whole-row drag', () => fixture(async page => {
  await pickUp(page, 'b', true);
  await moveOver(page, 'c');
  await drop(page);
  assert.deepEqual(await ids(page), ['a', 'c', 'b']);
  assert.deepEqual((await state(page)).selected, []);
}));

for (const count of [2, 5]) for (const source of ['c', 'b', 'expanded-b']) {
  test(`main item ${source} can move above the expanded first group with ${count} branches`, () => fixture(async page => {
    await page.evaluate(count => window.__test.setBranchCount(count), count);
    await expand(page, 'a');
    const dragged = source === 'expanded-b' ? 'b' : source;
    if (source === 'expanded-b') await expand(page, 'b');
    await pickUp(page, dragged);
    await moveOver(page, 'a');
    await drop(page);
    const ordered = dragged === 'c' ? ['c', 'a', 'b'] : ['b', 'a', 'c'];
    assert.deepEqual(await ids(page), ordered);
    assert.deepEqual(await branches(page, 'a'), Array.from({ length: count }, (_, i) => `a${i + 1}`));
    assert.deepEqual(await branches(page, 'b'), source === 'expanded-b' ? ['b1', 'b2'] : []);
    assert.deepEqual((await state(page)).saves, [{ ids: ordered, parentId: null }]);
    assert.deepEqual((await state(page)).selected, []);
  }));
}

for (const expanded of [false, true]) {
  test(`keyboard moves an item with branches ${expanded ? 'expanded' : 'collapsed'} above the expanded first group`, () => fixture(async page => {
    await page.evaluate(() => window.__test.setBranchCount(5));
    await expand(page, 'a');
    if (expanded) await expand(page, 'b');
    await label(page, 'b').focus();
    await page.keyboard.press('Space');
    await expect(label(page, 'b')).toHaveAttribute('aria-grabbed', 'true');
    await page.keyboard.press('ArrowUp');
    await page.waitForTimeout(350);
    await page.keyboard.press('Space');
    await expect.poll(() => ids(page)).toEqual(['b', 'a', 'c']);
    await expect(label(page, 'b')).toHaveAttribute('aria-disabled', 'false');
    assert.deepEqual(await branches(page, 'a'), ['a1', 'a2', 'a3', 'a4', 'a5']);
    assert.deepEqual(await branches(page, 'b'), expanded ? ['b1', 'b2'] : []);
    assert.deepEqual((await state(page)).saves, [{ ids: ['b', 'a', 'c'], parentId: null }]);
    assert.deepEqual((await state(page)).selected, []);
    await page.evaluate(() => window.__test.reload());
    assert.deepEqual(await ids(page), ['b', 'a', 'c']);
  }));
}

for (const expanded of [false, true]) {
  test(`main item stays visible through sorting, drop, and save with branches ${expanded ? 'expanded' : 'collapsed'}`, () => fixture(async page => {
    if (expanded) { await expand(page, 'a'); await expand(page, 'b'); }
    else await collapse(page, 'a');
    await page.evaluate(() => { window.__test.holdSave = true; });
    await trackSourceVisibility(page, 'a');
    await pickUp(page, 'a');
    await visibilityPhase(page, 'move');
    await moveOver(page, 'b');
    await visibilityPhase(page, 'drop');
    await drop(page);
    assert.equal((await state(page)).saves.length, 1);
    await visibilityPhase(page, 'saved');
    await page.evaluate(() => { window.__test.release(); });
    await expect(label(page, 'a')).toHaveAttribute('aria-disabled', 'false');
    await page.waitForTimeout(400);
    await assertSourceStayedVisible(page);
    assert.deepEqual(await ids(page), ['b', 'a', 'c']);
    assert.deepEqual(await branches(page, 'a'), expanded ? ['a1', 'a2'] : []);
    assert.deepEqual((await state(page)).selected, []);
  }));
}

for (const activeDocument of ['a', 'a1']) {
  test(`collapsed branches stay collapsed when their group moves with ${activeDocument} selected`, () => fixture(async page => {
    await page.evaluate(id => window.__test.navigate(id), activeDocument);
    await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'true');
    await collapse(page, 'a');
    await pickUp(page, 'a');
    await moveOver(page, 'b');
    await drop(page);
    await expect.poll(() => ids(page)).toEqual(['b', 'a', 'c']);
    await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'false');
    assert.deepEqual(await branches(page, 'a'), []);
    assert.deepEqual(await branches(page, 'b'), []);
    assert.deepEqual((await state(page)).selected, []);
    assert.equal((await state(page)).saves.length, 1);
  }));
}

test('collapsed branches survive another group moving, failed-save reload, metadata changes, and cancellation', () => fixture(async page => {
  await collapse(page, 'a');
  await page.evaluate(() => { window.__test.fail = true; });
  await pickUp(page, 'b'); await moveOver(page, 'c'); await drop(page);
  await expect.poll(() => ids(page)).toEqual(['a', 'b', 'c']);
  assert.equal((await state(page)).refreshes, 1);
  await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'false');
  await page.evaluate(() => { window.__test.editTitle(); });
  await expect(label(page, 'a')).toHaveText('Edited Alpha');
  await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'false');
  await page.evaluate(() => { window.__test.failRefresh = true; window.__test.holdSave = true; });
  await pickUp(page, 'b'); await moveOver(page, 'c'); await drop(page);
  await page.evaluate(() => { window.__test.release(); });
  await expect.poll(() => ids(page)).toEqual(['a', 'b', 'c']);
  await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'false');
  await pickUp(page, 'a'); await moveOver(page, 'b');
  await page.keyboard.press('Escape'); await drop(page);
  await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'false');
  assert.deepEqual(await branches(page, 'a'), []);
  assert.equal((await state(page)).saves.length, 2);
}));

test('navigation still expands the selected group, including another branch under the same main item', () => fixture(async page => {
  await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'true');
  await collapse(page, 'a');
  await page.evaluate(() => { window.__test.navigate('a1'); });
  await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'true');
  await collapse(page, 'a');
  await label(page, 'b').click();
  await expect(expansion(page, 'b')).toHaveAttribute('aria-expanded', 'true');
  await page.evaluate(() => { window.__test.navigate('a2'); });
  await expect(expansion(page, 'a')).toHaveAttribute('aria-expanded', 'true');
}));

test('a selected branch expands its group when documents finish loading', () => fixture(async page => {
  await collapse(page, 'a');
  await page.evaluate(() => { window.__test.unload(); window.__test.navigate('b1'); });
  await expect(label(page, 'b')).toHaveCount(0);
  await page.evaluate(() => window.__test.reload());
  await expect(expansion(page, 'b')).toHaveAttribute('aria-expanded', 'true');
  assert.deepEqual(await branches(page, 'b'), ['b1', 'b2']);
}));

test('branch drags affect only siblings and never activate their main item', () => fixture(async page => {
  await expand(page, 'a');
  await expand(page, 'b');
  await pickUp(page, 'a1');
  assert.equal(await label(page, 'a').getAttribute('aria-grabbed'), 'false');
  await moveOver(page, 'a2');
  await drop(page);
  assert.deepEqual(await ids(page), ['a', 'b', 'c']);
  assert.deepEqual(await branches(page, 'a'), ['a2', 'a1']);
  assert.deepEqual(await branches(page, 'b'), ['b1', 'b2']);
  assert.deepEqual((await state(page)).saves, [{ ids: ['a2', 'a1'], parentId: 'a' }]);
  assert.deepEqual((await state(page)).selected, []);
}));

test('cross-parent and main/branch targets cannot transfer a branch', () => fixture(async page => {
  await expand(page, 'a');
  await expand(page, 'b');
  await pickUp(page, 'a2', true);
  await moveOver(page, 'b1');
  await drop(page);
  assert.deepEqual(await branches(page, 'a'), ['a1', 'a2']);
  assert.deepEqual(await branches(page, 'b'), ['b1', 'b2']);
  assert.deepEqual(await ids(page), ['a', 'b', 'c']);
  assert.deepEqual((await state(page)).saves, []);
}));

test('no-op and Escape do not save or open an item', () => fixture(async page => {
  await pickUp(page, 'a');
  await drop(page);
  assert.deepEqual((await state(page)).saves, []);
  assert.deepEqual((await state(page)).selected, []);
  await pickUp(page, 'a');
  await moveOver(page, 'b');
  await page.keyboard.press('Escape');
  await drop(page);
  assert.deepEqual(await ids(page), ['a', 'b', 'c']);
  assert.deepEqual((await state(page)).saves, []);
  assert.equal(await label(page, 'a').evaluate(el => getComputedStyle(el).cursor), 'default');
  const count = (await state(page)).selected.length;
  await label(page, 'b').click();
  assert.equal((await state(page)).selected.length, count + 1);
}));

test('expand and menu controls do not drag; opening a menu disables row activation', () => fixture(async page => {
  const button = row(page, 'b').locator('button[aria-expanded]:not([aria-haspopup])');
  const box = await button.boundingBox();
  await button.hover(); await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 1, box.y + box.height / 2);
  assert.equal(await label(page, 'b').getAttribute('aria-grabbed'), 'false');
  assert.equal(await label(page, 'b').evaluate(el => getComputedStyle(el).cursor), 'default');
  await page.mouse.up();
  assert.deepEqual(await branches(page, 'b'), ['b1', 'b2']);
  assert.equal(await label(page, 'a').getAttribute('aria-grabbed'), 'false');
  await row(page, 'a').getByRole('button', { name: 'Actions for Alpha' }).click();
  await page.getByRole('menu').waitFor();
  assert.equal(await label(page, 'a').getAttribute('aria-disabled'), 'true');
  await page.getByRole('menuitem', { name: 'Copy as Markdown' }).click();
  assert.deepEqual((await state(page)).actions, ['copy:a']);
  assert.deepEqual((await state(page)).saves, []);
}));

test('keyboard moves stay in scope, Space drops, Escape cancels, and Enter opens', () => fixture(async page => {
  await label(page, 'a').focus();
  await page.keyboard.press('Space');
  await expect(label(page, 'a')).toHaveAttribute('aria-grabbed', 'true');
  await page.keyboard.press('ArrowDown');
  await page.waitForTimeout(300);
  await page.keyboard.press('Space');
  await expect.poll(() => ids(page)).toEqual(['b', 'a', 'c']);
  await page.waitForTimeout(400);
  assert.deepEqual((await state(page)).selected, []);
  await label(page, 'a').focus();
  await page.keyboard.press('Enter');
  assert.deepEqual((await state(page)).selected, ['a']);
  await page.keyboard.press('Space');
  await page.keyboard.press('ArrowUp');
  await page.waitForTimeout(300);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(400);
  assert.deepEqual(await ids(page), ['b', 'a', 'c']);
  assert.equal((await state(page)).saves.length, 1);
}));

test('failed saves reload authoritative order; reload failure preserves newer metadata', () => fixture(async page => {
  await page.evaluate(() => { window.__test.fail = true; });
  await pickUp(page, 'a'); await moveOver(page, 'b'); await drop(page);
  await expect.poll(() => ids(page)).toEqual(['a', 'b', 'c']);
  assert.equal((await state(page)).refreshes, 1);
  await expect(page.getByText('Could not save the order. Please try again.')).toBeVisible();
  await page.evaluate(() => { window.__test.failRefresh = true; window.__test.holdSave = true; });
  await pickUp(page, 'a'); await moveOver(page, 'b'); await drop(page);
  await page.evaluate(() => { window.__test.editTitle(); window.__test.release(); });
  await expect.poll(() => ids(page)).toEqual(['a', 'b', 'c']);
  assert.equal(await label(page, 'a').textContent(), 'Edited Alpha');
  assert.equal((await state(page)).refreshes, 2);
}));

test('a pending save serializes further drags and busy state prevents activation', () => fixture(async page => {
  await page.evaluate(() => { window.__test.holdSave = true; });
  await pickUp(page, 'a'); await moveOver(page, 'b'); await drop(page);
  assert.equal(await label(page, 'c').getAttribute('aria-disabled'), 'true');
  const first = await press(page, 'c');
  await page.mouse.move(first.x + 1, first.y);
  assert.equal(await label(page, 'c').evaluate(el => getComputedStyle(el).cursor), 'default');
  assert.equal(await label(page, 'c').getAttribute('aria-grabbed'), 'false');
  await drop(page);
  assert.equal(await label(page, 'c').evaluate(el => getComputedStyle(el).cursor), 'default');
  assert.equal((await state(page)).saves.length, 1);
  await page.evaluate(() => { window.__test.release(); });
  await expect(label(page, 'c')).toHaveAttribute('aria-disabled', 'false');
  await page.evaluate(() => { window.__test.setBusy(true); });
  await expect(label(page, 'c')).toHaveAttribute('aria-disabled', 'true');
  const second = await press(page, 'c');
  await page.mouse.move(second.x + 1, second.y);
  assert.equal(await label(page, 'c').evaluate(el => getComputedStyle(el).cursor), 'default');
  assert.equal(await label(page, 'c').getAttribute('aria-grabbed'), 'false');
  await drop(page);
  assert.equal((await state(page)).saves.length, 1);
}));

test('membership changes cancel a live drag, refresh, and do not save stale IDs', () => fixture(async page => {
  await expand(page, 'a');
  await pickUp(page, 'a1');
  await page.evaluate(() => { window.__test.removeBranch(); });
  await drop(page);
  await expect.poll(() => branches(page, 'a')).toEqual(['a1']);
  assert.deepEqual((await state(page)).saves, []);
  assert.equal((await state(page)).refreshes, 1);
  assert.equal(await label(page, 'a1').evaluate(el => getComputedStyle(el).cursor), 'default');
}));

test('sidebar auto-scroll works during a drag and unmount restores the cursor', () => fixture(async page => {
  await page.evaluate(() => { window.__test.manyIdeas(); });
  await pickUp(page, 'a');
  const viewport = page.locator('[data-slot="scroll-area-viewport"]');
  const box = await viewport.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height - 4, { steps: 12 });
  await expect.poll(() => viewport.evaluate(el => el.scrollTop)).toBeGreaterThan(0);
  await page.evaluate(() => { window.__test.unmount(); });
  await page.mouse.up();
  await expect.poll(() => page.evaluate(() => getComputedStyle(document.body).cursor)).not.toBe('grabbing');
  assert.deepEqual((await state(page)).saves, []);
}));
