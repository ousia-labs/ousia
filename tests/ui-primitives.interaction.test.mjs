// Headless functional/style checks only; no live data or screenshots.
import { after, before, test } from 'node:test';
import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';
import { chromium, expect } from '@playwright/test';
import { createServer } from 'vite';

let browser, server, url;
const styles = {};
before(async () => {
  server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false }, logLevel: 'error' });
  await server.listen();
  url = `http://127.0.0.1:${server.httpServer.address().port}/tests/ui-primitives.html`;
  browser = await chromium.launch({ channel: 'chrome', headless: true });
});
after(async () => {
  await browser?.close();
  await server?.close();
  if (process.env.OUSIA_UI_STYLE_REPORT) {
    await writeFile(process.env.OUSIA_UI_STYLE_REPORT, JSON.stringify(styles, null, 2));
  }
});

async function fixture(run) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  try {
    await page.goto(url);
    await expect(page.getByRole('button', { name: 'Actions', exact: true })).toBeVisible();
    await run(page);
    assert.deepEqual(errors, []);
  } finally { await page.close(); }
}

async function recordStyle(name, locator) {
  styles[name] = await locator.evaluate(element => {
    const style = getComputedStyle(element);
    const keys = ['animationName', 'animationDuration', 'backgroundColor', 'color',
      'borderRadius', 'fontSize', 'fontWeight', 'padding', 'pointerEvents', 'flexDirection'];
    return Object.fromEntries(keys.map(key => [key, style[key]]));
  });
}

async function didExit(page, slot) {
  await expect.poll(() => page.evaluate(slot => window.__uiAnimations.some(event =>
    event.slot === slot && event.state === 'closed' && event.name === 'exit'), slot)).toBe(true);
}

test('menu preserves open/close animations, disabled styling, keyboard selection, and focus return', () => fixture(async page => {
  const trigger = page.getByRole('button', { name: 'Actions', exact: true });
  await trigger.focus();
  await page.keyboard.press('Enter');
  const menu = page.getByRole('menu');
  await expect(menu).toHaveCSS('animation-name', 'enter');
  const disabled = page.getByRole('menuitem', { name: 'Unavailable', exact: true });
  await expect(disabled).toHaveAttribute('aria-disabled', 'true');
  await expect(disabled).toHaveCSS('pointer-events', 'none');
  await expect(disabled).toHaveCSS('opacity', '0.5');
  await recordStyle('menu', menu);
  await recordStyle('disabledMenuItem', disabled);
  await expect(page.getByRole('menuitem', { name: 'Choose', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByTestId('chosen')).toHaveText('1');
  await didExit(page, 'dropdown-menu-content');
  await expect(menu).toHaveCount(0);
  await expect(trigger).toBeFocused();
}));

test('select keeps disabled choices skipped and restores the chosen value and trigger focus', () => fixture(async page => {
  const trigger = page.getByRole('combobox', { name: 'Model' });
  await trigger.focus();
  await page.keyboard.press('Enter');
  const list = page.getByRole('listbox');
  await expect(list).toHaveCSS('animation-name', 'enter');
  const disabled = page.getByRole('option', { name: 'Unavailable model' });
  await expect(disabled).toHaveAttribute('aria-disabled', 'true');
  await expect(disabled).toHaveCSS('opacity', '0.5');
  await expect(disabled).toHaveCSS('pointer-events', 'none');
  await recordStyle('select', list);
  await recordStyle('disabledOption', disabled);
  await expect(page.getByRole('option', { name: 'Alpha' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('option', { name: 'Beta' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(trigger).toHaveText('Beta');
  // Radix Select unmounts its popup immediately when a choice is committed.
  await expect(list).toHaveCount(0);
  await expect(trigger).toBeFocused();
}));

test('dialog animates, traps keyboard focus, and closes with Escape', () => fixture(async page => {
  const trigger = page.getByRole('button', { name: 'Preferences', exact: true });
  await trigger.click();
  const dialog = page.getByRole('dialog', { name: 'Preferences' });
  await expect(dialog).toHaveCSS('animation-name', 'enter');
  const overlay = page.locator('[data-slot="dialog-overlay"]');
  await expect(overlay).toHaveCSS('animation-name', 'enter');
  await recordStyle('dialog', dialog);
  await recordStyle('overlay', overlay);
  const input = page.getByRole('textbox', { name: 'Name' });
  await expect(input).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await expect(dialog.getByRole('button', { name: 'Close' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(input).toBeFocused();
  await page.keyboard.press('Escape');
  await didExit(page, 'dialog-content');
  await expect(dialog).toHaveCount(0);
  await expect(trigger).toBeFocused();
}));

test('tooltip preserves delayed-open animation and dismisses with Escape', () => fixture(async page => {
  await page.getByRole('button', { name: 'Help', exact: true }).hover();
  const content = page.locator('[data-slot="tooltip-content"]');
  await expect(content).toHaveAttribute('data-state', 'delayed-open');
  await expect(content).toHaveCSS('animation-name', 'enter');
  await recordStyle('tooltip', content);
  await page.keyboard.press('Escape');
  await didExit(page, 'tooltip-content');
  await expect(content).toHaveCount(0);
}));

test('scrollbar orientations and slotted/disabled buttons retain their behavior', () => fixture(async page => {
  const vertical = page.locator('[data-slot="scroll-area-scrollbar"][data-orientation="vertical"]');
  const horizontal = page.locator('[data-slot="scroll-area-scrollbar"][data-orientation="horizontal"]');
  await expect(vertical).toHaveCSS('width', '10px');
  await expect(horizontal).toHaveCSS('height', '10px');
  await expect(horizontal).toHaveCSS('flex-direction', 'column');
  await recordStyle('verticalScrollbar', vertical);
  await recordStyle('horizontalScrollbar', horizontal);
  const link = page.getByRole('link', { name: 'Slotted link' });
  await expect(link).toHaveAttribute('data-slot', 'button');
  await recordStyle('slottedButton', link);
  await link.click();
  await expect(page).toHaveURL(/#destination$/);
  const disabled = page.getByRole('button', { name: 'Disabled button' });
  await expect(disabled).toBeDisabled();
  await expect(disabled).toHaveCSS('opacity', '0.5');
  await expect(disabled).toHaveCSS('pointer-events', 'none');
}));
