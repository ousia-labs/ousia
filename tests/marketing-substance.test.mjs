import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

const page = await readFile(new URL('../marketing/ousia/index.html', import.meta.url), 'utf8');
const css = await readFile(new URL('../marketing/ousia/styles.css', import.meta.url), 'utf8');
const ids = [...page.matchAll(/\bid="([^"]+)"/g)].map(match => match[1]);

test('in-page navigation and accessible labels resolve to unique targets', () => {
  assert.equal(new Set(ids).size, ids.length);
  for (const [, target] of page.matchAll(/href="#([^"]+)"/g)) assert.ok(ids.includes(target), target);
  for (const [, target] of page.matchAll(/aria-labelledby="([^"]+)"/g)) {
    assert.ok(ids.includes(target), target);
  }
});

test('the product page describes development availability without offering a download', () => {
  assert.match(page.replace(/<[^>]*>/g, ''), /Ousia is in development/);
  assert.match(page, /mailto:hello@ousia-labs\.com/);
  assert.doesNotMatch(page, /noindex|nofollow/);
  assert.ok(page.includes('rel="canonical" href="https://ousia-labs.com/ousia/"'));
  assert.doesNotMatch(page, /Moving out of the city|Think in Writing|ChatGPT subscription|<form\b|download=/);
});

test('responsive, keyboard, reduced-motion, and forced-colour treatments are present', () => {
  assert.match(css, /max-width: 800px/);
  assert.match(css, /max-width: 480px/);
  assert.match(css, /:focus-visible/);
  assert.match(css, /prefers-reduced-motion: reduce/);
  assert.match(css, /forced-colors: active/);
  assert.match(page, /class="skip-link"/);
});

test('font and icon are local assets and scripts only contain structured metadata', () => {
  assert.match(page, /href="\/assets\/app-icon\.png"/);
  assert.match(css, /url\('\/assets\/geist-latin\.woff2'\)/);
  for (const [, attrs, content] of page.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)) {
    assert.equal(attrs.trim(), 'type="application/ld+json"');
    assert.equal(JSON.parse(content)['@type'], 'SoftwareApplication');
  }
});

test('the ring retains its gradient while all surrounding colour is neutral', () => {
  assert.match(css, /conic-gradient\(from -42deg, #ff3b30, #ff9500, #ffcc00/);
  const surroundings = css.replace(/\.brand-ring\s*\{[^}]*\}/g, '');
  for (const [hex] of surroundings.matchAll(/#[\da-f]{6,8}\b/gi)) {
    assert.equal(hex.slice(1, 3), hex.slice(3, 5), hex);
    assert.equal(hex.slice(3, 5), hex.slice(5, 7), hex);
  }
  assert.doesNotMatch(css, /--green|#f6f5ef|#28372f/);
});
