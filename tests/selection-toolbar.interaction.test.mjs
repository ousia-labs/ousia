// Isolated functional DOM checks; no live documents, inference, or screenshots.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { expect } from '@playwright/test';
import { body, toolbar, bold, removeBold, fixture, select, flush, saved, replace } from './editor-interaction-helpers.mjs';

test(`desktop: bold/remove actions dismiss, allow reselection, and save/reload`, () => fixture(async page => {
  await expect(toolbar(page)).toHaveCount(0);
  await select(page, 6, 10);
  await expect(bold(page)).toHaveAttribute('aria-pressed', 'false');
  const selectedRect = await page.evaluate(() => {
    const rect = document.getSelection().getRangeAt(0).getBoundingClientRect();
    return { top: rect.top, bottom: rect.bottom };
  });
  await expect.poll(async () => (await toolbar(page).boundingBox()).y + (await toolbar(page).boundingBox()).height)
    .toBeLessThan(selectedRect.top);
  await bold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  assert.equal(await page.evaluate(() => document.getSelection().isCollapsed), true);
  assert.deepEqual(await body(page).locator('strong').allTextContents(), ['beta']);
  const weights = await body(page).locator('strong').evaluate(strong => ({
    marked: Number(getComputedStyle(strong).fontWeight), normal: Number(getComputedStyle(strong.parentElement).fontWeight),
  }));
  assert.ok(weights.marked > weights.normal);
  // The same range can be selected immediately, without reloading or moving elsewhere.
  await select(page, 6, 10);
  await expect(removeBold(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(removeBold(page)).toHaveCSS('font-weight', '700');
  await flush(page);
  assert.match((await saved(page)).content, /^Alpha \*\*beta\*\* gamma\./);
  await page.reload();
  await expect(body(page).locator('strong')).toHaveText('beta');
  await select(page, 6, 10);
  await expect(removeBold(page)).toBeVisible();
  await removeBold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  await expect(body(page).locator('strong')).toHaveCount(0);
  await flush(page);
  assert.match((await saved(page)).content, /^Alpha beta gamma\./);
  await page.reload();
  await expect(body(page)).toContainText('Alpha beta gamma.');
  await expect(body(page).locator('strong')).toHaveCount(0);
}));

test(`desktop: collapsed selection, outside focus, and read-only state hide the popup`, () => fixture(async page => {
  await select(page, 6, 10);
  await select(page, 10, 10);
  await expect(toolbar(page)).toHaveCount(0);
  await select(page, 6, 10);
  await page.getByLabel('Outside editor').focus();
  await expect(toolbar(page)).toHaveCount(0);
  await select(page, 6, 10);
  await page.evaluate(() => window.__test.lock(true));
  await expect(body(page)).toHaveAttribute('contenteditable', 'false');
  await expect(toolbar(page)).toHaveCount(0);
  await page.evaluate(() => window.__test.lock(false));
  await expect(body(page)).toHaveAttribute('contenteditable', 'true');
  await select(page, 6, 10);
  await expect(toolbar(page)).toBeVisible();
  assert.equal((await saved(page)).content.includes('**'), false);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);
}));

test(`desktop: keyboard bold, undo/redo, keyboard button activation, and Escape`, () => fixture(async page => {
  await select(page, 6, 10);
  await page.keyboard.press('ControlOrMeta+b');
  await expect(removeBold(page)).toBeVisible();
  await expect(body(page).locator('strong')).toHaveText('beta');
  await page.keyboard.press('ControlOrMeta+z');
  await expect(body(page).locator('strong')).toHaveCount(0);
  await page.keyboard.press('ControlOrMeta+Shift+z');
  await expect(body(page).locator('strong')).toHaveText('beta');
  // Native history restores a caret near the change; select text again before
  // testing keyboard activation of the selection-only formatting toolbar.
  await select(page, 6, 10);
  await expect(removeBold(page)).toBeVisible();
  await removeBold(page).focus();
  await page.keyboard.press('Enter');
  await expect(toolbar(page)).toHaveCount(0);
  // Tiptap restores keyboard focus on the next frame after closing the menu.
  await expect.poll(() => body(page).evaluate(root => root === document.activeElement)).toBe(true);
  await select(page, 6, 10);
  await expect(bold(page)).toBeVisible();
  await bold(page).focus();
  await page.keyboard.press('Escape');
  await expect(toolbar(page)).toHaveCount(0);
  await expect.poll(() => body(page).evaluate(root => root === document.activeElement)).toBe(true);
  await flush(page);
  assert.equal((await saved(page)).content.includes('**'), false);
}));

test(`desktop: whitespace and code block selections have no formatting popup`, () => fixture(async page => {
  await select(page, 5, 6, 0, 0, false);
  await expect(toolbar(page)).toHaveCount(0);
  await page.evaluate(() => window.__test.resetContent('```\nPlain code\n```'));
  await expect(body(page).locator('pre')).toContainText('Plain code');
  await select(page, 0, 5, 0, 0, false);
  await expect(toolbar(page)).toHaveCount(0);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);
}));

test('double-clicking a word opens the popup without programmatic selection', () => fixture(async page => {
  const point = await body(page).locator('p').first().evaluate(paragraph => {
    const range = document.createRange(); range.setStart(paragraph.firstChild, 6); range.setEnd(paragraph.firstChild, 10);
    const rect = range.getBoundingClientRect();
    return { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 };
  });
  await page.mouse.dblclick(point.x, point.y);
  await expect(toolbar(page)).toBeVisible();
  assert.equal(await page.evaluate(() => document.getSelection().toString()), 'beta');
  await bold(page).click();
  await flush(page);
  assert.match((await saved(page)).content, /^Alpha \*\*beta\*\* gamma\./);
}));

const additionalFormats = [
  { label: 'Italic', selector: 'em', before: '*', after: '*' },
  { label: 'Underline', selector: 'u', before: '<u>', after: '</u>' },
];
for (const format of additionalFormats) {
  test(`desktop: ${format.label} toggles, undoes/redoes, saves/reloads, and removes partial/mixed marks`, () => fixture(async page => {
    const button = () => page.getByRole('button', { name: format.label, exact: true });
    const marked = () => body(page).locator(format.selector);
    const apply = async () => {
      await button().click();
      await expect(toolbar(page)).toHaveCount(0);
    };
    await select(page, 6, 10);
    await expect(button()).toHaveAttribute('aria-pressed', 'false');
    await apply();
    await expect(marked()).toHaveText('beta');
    await page.keyboard.press('ControlOrMeta+z');
    await expect(marked()).toHaveCount(0);
    await page.keyboard.press('ControlOrMeta+Shift+z');
    await expect(marked()).toHaveText('beta');
    await flush(page);
    assert.ok((await saved(page)).content.startsWith(`Alpha ${format.before}beta${format.after} gamma.`));
    await page.reload();
    await expect(marked()).toHaveText('beta');
    await select(page, 6, 10);
    await expect(button()).toHaveAttribute('aria-pressed', 'true');
    await apply();
    await expect(marked()).toHaveCount(0);
    await flush(page);
    await replace(page, `Alpha beta ${format.before}gamma${format.after}.`);
    await select(page, 6, 12); // A mixed selection with only its final letter formatted.
    await expect(button()).toHaveAttribute('aria-pressed', 'true');
    await apply();
    await expect(marked()).toHaveText('amma');
    await flush(page);
    assert.equal((await saved(page)).content, `Alpha beta g${format.before}amma${format.after}.`);
    await page.reload();
    await expect(marked()).toHaveText('amma');
  }));
}

test(`desktop: combined formats round-trip and removal preserves unrelated styles`, () => fixture(async page => {
  const paragraphs = await body(page).locator(':scope > *').count();
  for (const label of ['Bold', 'Italic', 'Underline', 'Subtitle']) {
    await select(page, 6, 10);
    const button = page.getByRole('button', { name: label, exact: true });
    await button.click();
    await expect(toolbar(page)).toHaveCount(0);
  }
  await flush(page);
  await page.reload();
  await expect(body(page).locator('h2')).toHaveText('Alpha beta gamma.');
  assert.equal(await body(page).locator(':scope > *').count(), paragraphs);
  await expect(body(page).locator('em')).toHaveText('beta');
  await expect(body(page).locator('u')).toHaveText('beta');
  await select(page, 6, 10);
  for (const label of ['Bold', 'Italic', 'Underline', 'Subtitle']) {
    await expect(page.getByRole('button', { name: label, exact: true })).toHaveAttribute('aria-pressed', 'true');
  }
  await bold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  await expect(body(page).locator('strong')).toHaveCount(0);
  await expect(body(page).locator('h2')).toHaveText('Alpha beta gamma.');
  await expect(body(page).locator('em')).toHaveText('beta');
  await expect(body(page).locator('u')).toHaveText('beta');
  await flush(page);
  await page.reload();
  await expect(body(page).locator('u')).toHaveText('beta');
  await expect(body(page).locator('em')).toHaveText('beta');
  await select(page, 6, 10);
  await expect(bold(page)).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('button', { name: 'Subtitle', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Subtitle', exact: true }).click();
  await expect(body(page).locator('h2')).toHaveCount(0);
  await expect(body(page).locator('em')).toHaveText('beta');
  await expect(body(page).locator('u')).toHaveText('beta');
}));

test('literal formatting syntax and code survive round-trip without executing HTML', () => fixture(async page => {
  const literal = await page.evaluate(() => window.__test.roundTrip('<p>&lt;u&gt;literal&lt;/u&gt; *** [text] _ ~ ` &amp;</p>'));
  assert.equal(literal.text, '<u>literal</u> *** [text] _ ~ ` &');
  assert.equal(literal.normalized, literal.markdown);
  assert.ok(!literal.html.includes('<u>'));
  const code = await page.evaluate(() => window.__test.roundTrip('<p><code>&lt;u&gt;*bold*`code`</code></p>'));
  assert.equal(code.text, '<u>*bold*`code`');
  assert.equal(code.normalized, code.markdown);
  assert.ok(code.html.includes('<code>'));
  const multiline = await page.evaluate(() => window.__test.roundTrip('<p><strong><em>One<br>Two</em></strong></p>'));
  assert.equal(multiline.normalized, multiline.markdown);
  assert.ok(multiline.html.includes('<strong>') && multiline.html.includes('<em>') && multiline.html.includes('<br>'));
  await page.evaluate(() => window.__test.resetContent('<u onclick="alert(1)">Unsafe</u> <span data-ousia-subtitle style="display:none">visible</span> <script>throw new Error("executed")</script>'));
  await expect(body(page)).toContainText('Unsafe');
  // Paragraph spacing uses legitimate editor-owned inline styles.
  await expect(body(page).locator('[onclick], span[style], script')).toHaveCount(0);
}));

test(`desktop: inline bold is independent of heading structure`, () => fixture(async page => {
  await replace(page, '## Alpha beta gamma.');
  await select(page, 6, 10);
  await expect(bold(page)).toHaveAttribute('aria-pressed', 'false');
  await expect(page.getByRole('button', { name: 'Subtitle', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('ControlOrMeta+b');
  await expect(body(page).locator('h2 strong')).toHaveText('beta');
  await page.keyboard.press('ControlOrMeta+z');
  await expect(body(page).locator('strong')).toHaveCount(0);
  await expect(body(page).locator('h2')).toHaveText('Alpha beta gamma.');
  await page.keyboard.press('ControlOrMeta+Shift+z');
  await expect(body(page).locator('h2 strong')).toHaveText('beta');
  await flush(page);
  assert.equal((await saved(page)).content, '## Alpha **beta** gamma.');
}));

test(`desktop: any bold in mixed/multiple paragraphs offers removal`, () => fixture(async page => {
  await replace(page, 'Alpha **beta** gamma.\n\nDelta epsilon zeta.');
  await select(page, 0, 13, 0, 1);
  await expect(removeBold(page)).toBeVisible();
  await removeBold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  await flush(page);
  assert.equal((await saved(page)).content, 'Alpha beta gamma.\n\nDelta epsilon zeta.');
  await select(page, 0, 13, 0, 1);
  await bold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  await flush(page);
  assert.equal((await saved(page)).content, '**Alpha beta gamma.**\n\n**Delta epsilon** zeta.');
  await page.reload();
  await expect(body(page).locator('strong')).toHaveCount(2);
  await select(page, 0, 13, 0, 1);
  await removeBold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  await flush(page);
  assert.equal((await saved(page)).content, 'Alpha beta gamma.\n\nDelta epsilon zeta.');
}));

test(`desktop: partial bold removal preserves unselected bold and mark boundaries`, () => fixture(async page => {
  await replace(page, 'Alpha beta **gamma**.');
  await select(page, 6, 12); // Only the last selected letter is bold.
  await expect(removeBold(page)).toBeVisible();
  await removeBold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  await flush(page);
  assert.equal((await saved(page)).content, 'Alpha beta g**amma**.');
  assert.deepEqual(await body(page).locator('strong').allTextContents(), ['amma']);
  await page.keyboard.press('ControlOrMeta+z');
  assert.deepEqual(await body(page).locator('strong').allTextContents(), ['gamma']);
  await flush(page);
  await replace(page, 'Alpha **beta** gamma.');
  await select(page, 0, 6); // Adjacent bold is not part of this range.
  await expect(bold(page)).toBeVisible();
  await expect(removeBold(page)).toHaveCount(0);
}));

test('desktop popup follows settings radii with roomier, separate inset button surfaces', () => fixture(async page => {
  await select(page, 6, 10);
  const metrics = await toolbar(page).evaluate(menu => {
    const probe = document.createElement('span');
    probe.style.cssText = 'display:block;background:var(--color-control-hover)';
    probe.className = 'rounded-lg';
    document.body.append(probe);
    const outerRadius = getComputedStyle(probe).borderRadius;
    probe.className = 'rounded-md';
    const buttonRadius = getComputedStyle(probe).borderRadius;
    const hoverColor = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return { height: menu.getBoundingClientRect().height, outerRadius, buttonRadius, hoverColor,
      normalColor: getComputedStyle(menu).backgroundColor };
  });
  assert.equal(metrics.height, 34);
  await expect(toolbar(page)).toHaveCSS('border-radius', metrics.outerRadius);
  assert.equal(await toolbar(page).getByRole('button').count(), 6);
  const menu = await toolbar(page).boundingBox();
  let previous;
  for (const button of await toolbar(page).getByRole('button').all()) {
    const box = await button.boundingBox();
    assert.equal(box.height, 24);
    assert.equal(box.width, 24);
    await expect(button).toHaveCSS('border-radius', metrics.buttonRadius);
    await expect(button).toHaveCSS('font-size', '16px');
    assert.ok(box.y > menu.y && box.y + box.height < menu.y + menu.height);
    if (previous) assert.ok(box.x > previous.x + previous.width);
    previous = box;
  }
  await expect(bold(page)).toHaveCSS('font-weight', '700');
  await bold(page).hover();
  await expect(bold(page)).toHaveCSS('background-color', metrics.hoverColor);
  await expect(toolbar(page)).toHaveCSS('background-color', metrics.normalColor);
  await expect(page.getByRole('button', { name: 'Italic', exact: true })).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  await bold(page).click();
  await page.mouse.move(0, 0);
  await select(page, 6, 10);
  await expect(bold(page)).toHaveAttribute('aria-pressed', 'true');
  await expect(bold(page)).toHaveCSS('background-color', metrics.hoverColor);
  await expect(page.getByRole('button', { name: 'Italic', exact: true })).toHaveAttribute('aria-pressed', 'false');
}));

test(`desktop: formatting uses shared dark hover/focus tooltips without changing selection`, () => fixture(async page => {
  await select(page, 6, 10);
  await expect(toolbar(page).locator('[title]')).toHaveCount(0);
  assert.equal(await toolbar(page).getAttribute('title'), null);
  for (const label of ['Bold', 'Italic', 'Underline', 'Subtitle', 'Bullet list', 'Numbered list']) {
    const button = page.getByRole('button', { name: label, exact: true });
    await expect(button).toBeVisible();
    assert.equal(await button.getAttribute('title'), null);
    await button.hover();
    await expect(page.getByRole('tooltip', { name: label, exact: true })).toBeVisible();
    const content = page.locator('[data-slot="tooltip-content"]:not([data-state="closed"])');
    const colors = await content.evaluate(node => {
      const style = getComputedStyle(node);
      const probe = document.createElement('div');
      probe.style.background = 'var(--foreground, #000)';
      probe.style.color = 'var(--background, #fff)';
      document.body.append(probe);
      const reference = getComputedStyle(probe);
      const result = { background: style.backgroundColor, color: style.color,
        referenceBackground: reference.backgroundColor, referenceColor: reference.color };
      probe.remove();
      return result;
    });
    assert.equal(colors.background, colors.referenceBackground);
    assert.equal(colors.color, colors.referenceColor);
    await expect(content).toHaveCSS('font-size', '12px');
    await expect(content).toHaveCSS('padding', '6px 12px');
    await expect(content.locator('[data-slot="tooltip-arrow"]')).toHaveCount(1);
    assert.equal(await page.evaluate(() => document.getSelection().toString()), 'beta');
  }
  await page.mouse.move(0, 0);
  await expect(page.getByRole('tooltip')).toHaveCount(0);
  await bold(page).focus();
  await expect(page.getByRole('tooltip', { name: 'Bold', exact: true })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(toolbar(page)).toHaveCount(0);
  await expect(page.getByRole('tooltip')).toHaveCount(0);
  await expect(body(page).locator('strong')).toHaveText('beta');
}));

test('bold preserves web and app links through saving and reopening', () => fixture(async page => {
  await page.evaluate(() => window.__test.resetContent('Read [this](https://example.com) and [feedback](ousia:feedback).'));
  await expect(body(page).locator('a')).toHaveCount(2);
  await select(page, 5, 22);
  await bold(page).click();
  await flush(page);
  assert.equal((await saved(page)).content, 'Read [**this**](https://example.com) **and** [**feedback**](ousia:feedback).');
  await page.reload();
  await expect(body(page).locator('a')).toHaveCount(2);
  assert.deepEqual(await body(page).locator('a').evaluateAll(links => links.map(link => link.getAttribute('href'))),
    ['https://example.com', 'ousia:feedback']);
  assert.deepEqual(await body(page).locator('a strong').allTextContents(), ['this', 'feedback']);
  await select(page, 5, 22);
  await removeBold(page).click();
  await expect(toolbar(page)).toHaveCount(0);
  await flush(page);
  assert.equal((await saved(page)).content, 'Read [this](https://example.com) and [feedback](ousia:feedback).');
  assert.deepEqual(await body(page).locator('a').evaluateAll(links => links.map(link => link.getAttribute('href'))),
    ['https://example.com', 'ousia:feedback']);
}));

test(`desktop: popup follows scrolling and never leaks into another document`, () => fixture(async page => {
  await select(page, 0, 5, 1);
  const before = (await toolbar(page).boundingBox()).y;
  const viewport = page.locator('[data-slot="scroll-area-viewport"]');
  await viewport.evaluate(view => { view.scrollTop = 12; });
  const geometry = await viewport.evaluate(view => ({
    top: view.scrollTop, height: view.clientHeight, scrollHeight: view.scrollHeight,
    selectionTop: document.getSelection().getRangeAt(0).getBoundingClientRect().top,
  }));
  assert.equal(geometry.top, 12, JSON.stringify({ geometry }));
  await expect.poll(async () => (await toolbar(page).boundingBox()).y, { message: JSON.stringify(geometry) }).toBeLessThan(before - 8);
  await page.evaluate(() => window.__test.switchDocument('b'));
  await expect(body(page)).toHaveText('An untouched document.');
  await expect(toolbar(page)).toHaveCount(0);
  await select(page, 3, 12);
  await bold(page).click();
  await flush(page);
  assert.equal(await page.evaluate(() => window.__test.read('a').content.includes('**')), false);
  assert.equal(await page.evaluate(() => window.__test.read('b').content), 'An **untouched** document.');
  await page.evaluate(() => window.__test.unmount());
  await expect(toolbar(page)).toHaveCount(0);
}));

test('desktop popup labels follow the UI language', () => fixture(async page => {
  await page.evaluate(() => window.__test.locale('de'));
  await body(page).evaluate(root => {
    root.focus();
    const range = document.createRange(); range.setStart(root.firstChild.firstChild, 6); range.setEnd(root.firstChild.firstChild, 10);
    document.getSelection().removeAllRanges(); document.getSelection().addRange(range);
    document.dispatchEvent(new Event('selectionchange'));
  });
  await expect(page.getByRole('toolbar', { name: 'Textformatierung' })).toBeVisible();
  await page.getByRole('button', { name: 'Fett', exact: true }).hover();
  await expect(page.getByRole('tooltip', { name: 'Fett', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Fett', exact: true }).click();
  await expect(page.getByRole('tooltip')).toHaveCount(0);
  await expect(body(page).locator('strong')).toHaveText('beta');
  await select(page, 6, 10, 0, 0, false);
  await expect(page.getByRole('button', { name: 'Fett', exact: true })).toHaveAttribute('aria-pressed', 'true');
  assert.deepEqual(await page.getByRole('toolbar', { name: 'Textformatierung' }).getByRole('button').allTextContents(), ['B', 'I', 'U', 'T', '', '']);
  await expect(page.getByRole('button', { name: 'Aufzählung', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Nummerierte Liste', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Kursiv', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Unterstrichen', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Untertitel', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Fett', exact: true }).click();
  await expect(body(page).locator('strong')).toHaveCount(0);
}));

const outline = page => page.getByRole('navigation', { name: 'Document outline', exact: true });
const outlineEntries = page => outline(page).locator('[data-outline-id]');
test('desktop outline reserves a compact lane at different widths without overflowing into writing', () => fixture(async page => {
  await replace(page, `## ${'Alongunbrokenheading'.repeat(8)}\n\nBody.`);
  for (const width of [1280, 900, 640]) {
    await page.setViewportSize({ width, height: 750 });
    for (const panelOpen of [false, true]) {
      await page.evaluate(open => window.__test.setPanelOpen(open), panelOpen);
      await expect(page.locator('[data-fixture-panel]')).toHaveCount(panelOpen ? 1 : 0);
      const layout = await outline(page).evaluate(nav => {
        const surface = nav.closest('.draft-editor-surface').getBoundingClientRect();
        const main = nav.parentElement.querySelector('.draft-editor-main').getBoundingClientRect();
        const rect = nav.getBoundingClientRect();
        return { lane: rect.width, expected: Math.min(9 * parseFloat(getComputedStyle(document.documentElement).fontSize), surface.width * .2),
          paddingLeft: getComputedStyle(nav).paddingLeft, paddingRight: getComputedStyle(nav).paddingRight,
          separate: rect.right <= main.left,
          within: [...nav.querySelectorAll('button')].every(button => button.getBoundingClientRect().right <= main.left),
          noOverflow: nav.scrollWidth <= nav.clientWidth };
      });
      assert.ok(Math.abs(layout.lane - layout.expected) < 1, JSON.stringify({ width, panelOpen, layout }));
      assert.equal(layout.paddingLeft, '20px');
      assert.equal(layout.paddingRight, '0px');
      assert.ok(layout.separate && layout.within && layout.noOverflow, JSON.stringify({ width, panelOpen, layout }));
    }
  }
}));

test('desktop writing grows to its cap, then centers its surplus space and retains the feedback gutter', () => fixture(async page => {
  await replace(page, '## One section\n\nBody.');
  for (const width of [1600, 1280, 900, 640]) {
    await page.setViewportSize({ width, height: 750 });
    for (const panelOpen of [false, true]) {
      await page.evaluate(open => window.__test.setPanelOpen(open), panelOpen);
      await expect(page.locator('[data-fixture-panel]')).toHaveCount(panelOpen ? 1 : 0);
      const layout = await page.locator('.draft-editor-main').evaluate(main => {
        const mainBox = main.getBoundingClientRect();
        const frame = main.querySelector('.draft-body-frame');
        const body = main.querySelector('.tiptap').getBoundingClientRect();
        const title = main.querySelector('.draft-title-content').getBoundingClientRect();
        const titleFrame = main.querySelector('.draft-title-frame').getBoundingClientRect();
        const frameBox = frame.getBoundingClientRect();
        const expectedWidth = Math.min(mainBox.width, 62 * parseFloat(getComputedStyle(document.documentElement).fontSize));
        return { frameOffset: frameBox.left - mainBox.left, rightSpace: mainBox.right - frameBox.right,
          expectedSpace: (mainBox.width - expectedWidth) / 2,
          frameWidth: frameBox.width, expectedWidth,
          titleOffset: titleFrame.left - mainBox.left, titleWidth: titleFrame.width,
          bodyInset: body.left - frameBox.left,
          centersAlign: Math.abs((body.left + body.right) / 2 - (title.left + title.right) / 2) < 1,
          gutter: getComputedStyle(frame).paddingRight };
      });
      assert.ok(Math.abs(layout.frameOffset - layout.expectedSpace) < 1, JSON.stringify({ width, panelOpen, layout }));
      assert.ok(Math.abs(layout.rightSpace - layout.expectedSpace) < 1, JSON.stringify({ width, panelOpen, layout }));
      assert.equal(layout.titleOffset, layout.frameOffset);
      assert.equal(layout.titleWidth, layout.frameWidth);
      assert.ok(Math.abs(layout.frameWidth - layout.expectedWidth) < 1);
      assert.equal(layout.bodyInset, 24);
      assert.equal(layout.gutter, width >= 1280 ? '64px' : '56px');
      assert.ok(layout.centersAlign, JSON.stringify({ width, panelOpen, layout }));
    }
  }
}));

test('desktop capped document adds half of each wide-window increase to each margin with or without subtitles', () => fixture(async page => {
  for (const content of ['Body.', '## One section\n\nBody.']) {
    await replace(page, content);
    let previous;
    for (const width of [1280, 1600, 1920]) {
      await page.setViewportSize({ width, height: 750 });
      const layout = await page.locator('.draft-editor-main').evaluate(main => {
        const parent = main.getBoundingClientRect();
        const frame = main.querySelector('.draft-body-frame').getBoundingClientRect();
        const prose = main.querySelector('.tiptap').getBoundingClientRect();
        return { left: frame.left - parent.left, right: parent.right - frame.right,
          frameWidth: frame.width, proseWidth: prose.width };
      });
      assert.ok(Math.abs(layout.left - layout.right) < 1);
      if (previous) {
        assert.equal(layout.frameWidth, previous.layout.frameWidth);
        assert.equal(layout.proseWidth, previous.layout.proseWidth);
        assert.equal(layout.left - previous.layout.left, (width - previous.width) / 2);
        assert.equal(layout.right - previous.layout.right, (width - previous.width) / 2);
      }
      previous = { width, layout };
    }
  }
}));

test('desktop writing keeps its reserved column through first/last subtitles, undo/redo, and document changes', () => fixture(async page => {
  const geometry = () => page.evaluate(() => {
    const surface = document.querySelector('.draft-editor-surface');
    const box = node => {
      const rect = node.getBoundingClientRect();
      return { x: rect.x, width: rect.width };
    };
    return { main: box(surface.querySelector('.draft-editor-main')),
      title: box(surface.querySelector('.draft-title-content')),
      body: box(surface.querySelector('.tiptap')),
      header: box(surface.querySelector('.draft-editor-header')) };
  });
  await expect(outline(page)).toHaveCount(0);
  const original = await geometry();
  const surface = await page.locator('.draft-editor-surface').boundingBox();
  assert.ok(original.main.x > surface.x);
  const unchanged = async () => assert.deepEqual(await geometry(), original);
  await select(page, 6, 10);
  await page.getByRole('button', { name: 'Subtitle', exact: true }).click();
  await expect(outlineEntries(page)).toHaveText(['Alpha beta gamma.']);
  await unchanged();
  await page.keyboard.press('ControlOrMeta+z');
  await expect(outline(page)).toHaveCount(0);
  await unchanged();
  await page.keyboard.press('ControlOrMeta+Shift+z');
  await expect(outline(page)).toBeVisible();
  await unchanged();
  await select(page, 6, 10);
  await page.getByRole('button', { name: 'Subtitle', exact: true }).click();
  await expect(outline(page)).toHaveCount(0);
  await unchanged();
  await replace(page, '##');
  await expect(outline(page)).toHaveCount(0);
  await unchanged();
  await replace(page, '## A section\n\nBody.');
  await expect(outlineEntries(page)).toHaveText(['A section']);
  await unchanged();
  await page.evaluate(() => window.__test.switchDocument('b'));
  await expect(body(page)).toHaveText('An untouched document.');
  await expect(outline(page)).toHaveCount(0);
  await unchanged();
  await page.evaluate(() => window.__test.switchDocument('a'));
  await expect(outline(page)).toBeVisible();
  await unchanged();
}));

test(`desktop: subtitle toggles whole paragraphs, persists as headings, and updates the outline`, () => fixture(async page => {
  await expect(outline(page)).toHaveCount(0);
  const subtitle = () => page.getByRole('button', { name: 'Subtitle', exact: true });
  await select(page, 6, 10);
  await subtitle().click();
  await expect(toolbar(page)).toHaveCount(0);
  await expect(body(page).locator('h2')).toHaveText('Alpha beta gamma.');
  await expect(outlineEntries(page)).toHaveText(['Alpha beta gamma.']);
  const style = await body(page).locator('h2').evaluate(node => ({
    size: parseFloat(getComputedStyle(node).fontSize), normal: parseFloat(getComputedStyle(node.parentElement).fontSize),
    weight: getComputedStyle(node).fontWeight,
  }));
  assert.equal(style.size, style.normal * 1.25);
  assert.equal(style.weight, '700');
  await page.keyboard.press('ControlOrMeta+z');
  await expect(outline(page)).toHaveCount(0);
  await page.keyboard.press('ControlOrMeta+Shift+z');
  await expect(outline(page)).toBeVisible();
  await flush(page);
  assert.ok((await saved(page)).content.startsWith('## Alpha beta gamma.\n\n'));
  assert.ok(!/data-toc-id|data-ousia-subtitle|id=/.test((await saved(page)).content));
  await page.reload();
  await expect(outlineEntries(page)).toHaveText(['Alpha beta gamma.']);
  await select(page, 0, 5, 0, 1); // Any heading within a mixed block selection offers removal.
  await expect(subtitle()).toHaveAttribute('aria-pressed', 'true');
  await subtitle().click();
  await expect(body(page).locator('h2')).toHaveCount(0);
  await expect(outline(page)).toHaveCount(0);
  await flush(page);
  assert.ok((await saved(page)).content.startsWith('Alpha beta gamma.\n\nDelta epsilon zeta.'));
}));

test(`desktop: outline uses unique Tiptap anchors, scrolls, stays read-only, and never saves navigation`, () => fixture(async page => {
  const filler = Array.from({ length: 18 }, (_, i) => `Paragraph ${i}.`).join('\n\n');
  await replace(page, `## Repeated\n\n${filler}\n\n## Repeated\n\n${filler}`);
  await expect(outlineEntries(page)).toHaveText(['Repeated', 'Repeated']);
  const ids = await outline(page).locator('[data-outline-id]').evaluateAll(nodes => nodes.map(node => node.dataset.outlineId));
  assert.equal(new Set(ids).size, 2);
  assert.ok(ids.every(Boolean));
  assert.deepEqual(ids, await body(page).locator('h2').evaluateAll(nodes => nodes.map(node => node.dataset.tocId)));
  await page.evaluate(() => window.__test.lock(true));
  await expect(body(page)).toHaveAttribute('contenteditable', 'false');
  const scroll = page.locator('[data-slot="scroll-area-viewport"]');
  const before = await page.evaluate(() => structuredClone(window.__test.saves));
  assert.deepEqual(before, []);
  await outline(page).getByRole('button', { name: 'Repeated', exact: true }).nth(1).click();
  assert.ok(await scroll.evaluate(node => node.scrollTop) > 200);
  const headingOffset = await body(page).locator('h2').nth(1).evaluate(node => {
    const viewport = node.closest('[data-slot="scroll-area-viewport"]');
    return node.getBoundingClientRect().top - viewport.getBoundingClientRect().top;
  });
  assert.ok(Math.abs(headingOffset - 8) < 2);
  await outline(page).getByRole('button', { name: 'Formatting test', exact: true }).click();
  assert.equal(await scroll.evaluate(node => node.scrollTop), 0);
  await flush(page);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), before);
  await page.evaluate(() => window.__test.switchDocument('b'));
  await expect(body(page)).toContainText('An untouched document.');
  await expect(outline(page)).toHaveCount(0);
  await page.evaluate(() => window.__test.switchDocument('a'));
  await expect(outlineEntries(page)).toHaveText(['Repeated', 'Repeated']);
  await page.evaluate(() => window.__test.unmount());
  await expect(outline(page)).toHaveCount(0);
}));

test(`desktop: heading text edits update labels and one-way old subtitles keep surrounding text`, () => fixture(async page => {
  await page.evaluate(() => window.__test.resetContent('Alpha <span data-ousia-subtitle>beta</span> gamma.'));
  await expect(body(page).locator('h2')).toHaveText('Alpha beta gamma.');
  await expect(outlineEntries(page)).toHaveText(['Alpha beta gamma.']);
  await select(page, 0, 17);
  await page.keyboard.insertText('A new section');
  await expect(outlineEntries(page)).toHaveText(['A new section']);
  await flush(page);
  assert.equal((await saved(page)).content, '## A new section');
  await page.reload();
  await expect(body(page).locator('h2')).toHaveText('A new section');
  await replace(page, '##');
  await expect(body(page).locator('h2')).toHaveCount(1);
  await expect(outline(page)).toHaveCount(0);
}));

test(`desktop: assigning outline IDs on reopen never saves noncanonical source Markdown`, () => fixture(async page => {
  const original = '## A section\n\nA # literal.';
  await page.evaluate(content => window.__test.resetContent(content), original);
  await expect(outline(page)).toBeVisible();
  await page.reload();
  await expect(outline(page)).toBeVisible();
  await flush(page);
  assert.equal((await saved(page)).content, original);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);
}));

test(`desktop: borderless tree uses the document title as its root with no minimize control`, () => fixture(async page => {
  await replace(page, '## One section\n\nText.\n\n## Another section\n\nMore text.');
  const root = outline(page).getByRole('button', { name: 'Formatting test', exact: true });
  await expect(root).toBeVisible();
  await expect(root).toHaveText('Formatting test');
  await expect(outline(page).getByRole('button')).toHaveCount(3);
  await expect(outline(page).locator('svg, [aria-expanded], [data-collapsed], .document-outline-root-line')).toHaveCount(0);
  await expect(outline(page)).toHaveCSS('border-top-width', '0px');
  await expect(outline(page)).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
  const lines = await outline(page).evaluate(nav => ({
    stem: getComputedStyle(nav.querySelector('ol'), '::before').borderLeftWidth,
    branches: [...nav.querySelectorAll('li')].map(node => ({
      stem: getComputedStyle(node, '::before').borderLeftWidth,
      branch: getComputedStyle(node, '::after').borderTopWidth,
    })),
  }));
  assert.equal(lines.stem, '1px');
  assert.ok(lines.branches.every(line => line.stem === '1px' && line.branch === '1px'));
  await expect(outline(page).locator('[title]')).toHaveCount(0);
  const position = await outline(page).evaluate(nav => {
    const surface = nav.closest('.draft-editor-surface');
    const rect = nav.getBoundingClientRect(), parent = surface.getBoundingClientRect();
    const main = surface.querySelector('.draft-editor-main').getBoundingClientRect();
    const header = surface.querySelector('.draft-editor-header').getBoundingClientRect();
    return { top: rect.top - parent.top, left: rect.left - parent.left,
      fullHeight: rect.height === parent.height, reserved: rect.right <= main.left,
      headerSameRow: header.top === parent.top };
  });
  assert.deepEqual(position, { top: 0, left: 0, fullHeight: true, reserved: true, headerSameRow: true });
}));

test(`desktop: long root/subtitle titles wrap within navigation and title changes stay live`, () => fixture(async page => {
  const title = 'An unusually long document title that still fits the normal title limit';
  const subtitle = 'AverylongsubtitleWithoutSpaces'.repeat(5);
  await replace(page, `## ${subtitle}\n\nBody.`);
  await page.evaluate(title => window.__test.setTitle(title), title);
  const root = outline(page).getByRole('button', { name: title, exact: true });
  await expect(root).toBeVisible();
  const metrics = await outline(page).evaluate(nav => {
    const rect = nav.getBoundingClientRect();
    return [...nav.querySelectorAll('button')].map(button => {
      const box = button.getBoundingClientRect(), style = getComputedStyle(button);
      return { wraps: box.height > parseFloat(style.lineHeight) + parseFloat(style.paddingTop) + parseFloat(style.paddingBottom),
        within: box.left >= rect.left && box.right <= rect.right, noOverflow: button.scrollWidth <= button.clientWidth };
    });
  });
  assert.ok(metrics.every(metric => metric.wraps && metric.within && metric.noOverflow));
  await flush(page);
  const before = await page.evaluate(() => structuredClone(window.__test.saves));
  await root.focus();
  await page.keyboard.press('Enter');
  await flush(page);
  assert.deepEqual(await page.evaluate(() => window.__test.saves), before);
  await page.evaluate(() => window.__test.setTitle(''));
  await expect(outline(page).locator('.document-outline-root')).toHaveText('Document title');
}));

test('desktop outline starts above the real header boundary and retains its column with the analysis panel open', () => fixture(async page => {
  await replace(page, '## A section\n\nBody.');
  const check = async () => {
    const layout = await outline(page).evaluate(nav => {
      const surface = nav.closest('.draft-editor-surface');
      const rect = nav.getBoundingClientRect(), parent = surface.getBoundingClientRect();
      const header = surface.querySelector('.draft-editor-header').getBoundingClientRect();
      const root = nav.querySelector('.document-outline-root').getBoundingClientRect();
      return { atTop: rect.top === parent.top, atLeft: rect.left === parent.left,
        separate: rect.right <= header.left, rootAboveHeaderBottom: root.top < header.bottom };
    });
    assert.deepEqual(layout, { atTop: true, atLeft: true, separate: true, rootAboveHeaderBottom: true });
  };
  await expect(page.locator('[data-fixture-draft-header]')).toBeVisible();
  await check();
  await page.evaluate(() => window.__test.setPanelOpen(true));
  await expect(page.locator('[data-fixture-panel]')).toBeVisible();
  await check();
  await page.evaluate(() => window.__test.setPanelOpen(false));
  await expect(page.locator('[data-fixture-draft-header]')).toBeVisible();
  await check();
  assert.deepEqual(await page.evaluate(() => window.__test.saves), []);
}));

test('headings round-trip marks and hard breaks while ordinary heading syntax stays literal', () => fixture(async page => {
  const result = await page.evaluate(() => window.__test.roundTrip('<h2 id="transient" data-toc-id="transient"><em>First</em><br><u>Second</u></h2><p>## Literal</p>'));
  assert.equal(result.markdown, '## *First*\n<u>Second</u>\n\n\\#\\# Literal');
  assert.equal(result.normalized, result.markdown);
  assert.equal(result.html, '<h2><em>First</em><br><u>Second</u></h2><p>## Literal</p>');
}));
