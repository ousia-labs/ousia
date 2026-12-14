import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

const page = await readFile(new URL('../marketing/ousia/index.html', import.meta.url), 'utf8');
const home = await readFile(new URL('../marketing/index.html', import.meta.url), 'utf8');
const css = await readFile(new URL('../marketing/ousia/styles.css', import.meta.url), 'utf8');
const ids = [...page.matchAll(/\bid="([^"]+)"/g)].map(match => match[1]);
const invitation = 'https://testflight.apple.com/join/3AeRm5SP';

test('all shared pages use the same opaque ring PNG for link previews', async () => {
  const asset = '/assets/ousia-ring-share.png';
  const url = 'https://ousia-labs.com' + asset;
  const png = await readFile(new URL('../marketing/public' + asset, import.meta.url));
  assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
  assert.equal(png[25], 2, 'PNG uses RGB without an alpha channel');
  for (const path of ['index.html', 'ousia/index.html', 'ousia/privacy/index.html', 'ousia/support/index.html']) {
    const html = await readFile(new URL('../marketing/' + path, import.meta.url), 'utf8');
    const tags = [...html.matchAll(/<meta (?:property|name)="([^"]+)" content="([^"]+)"/g)];
    for (const name of ['og:image', 'twitter:image']) {
      assert.deepEqual(tags.filter(tag => tag[1] === name).map(tag => tag[2]), [url], path);
    }
    const metadata = Object.fromEntries(tags.map(([, key, value]) => [key, value]));
    assert.equal(metadata['og:image:type'], 'image/png');
    assert.equal(metadata['og:image:width'], String(png.readUInt32BE(16)));
    assert.equal(metadata['og:image:height'], String(png.readUInt32BE(20)));
    assert.match(metadata['og:image:alt'], /ring on a white background/);
    assert.equal(metadata['twitter:image:alt'], metadata['og:image:alt']);
  }
});

test('in-page navigation and accessible labels resolve to unique targets', () => {
  assert.equal(new Set(ids).size, ids.length);
  for (const [, target] of page.matchAll(/href="#([^"]+)"/g)) assert.ok(ids.includes(target), target);
  for (const [, target] of page.matchAll(/aria-labelledby="([^"]+)"/g)) {
    assert.ok(ids.includes(target), target);
  }
});

test('both pages link to the macOS beta and announce the upcoming Windows version', () => {
  for (const html of [home, page]) {
    const links = [...html.matchAll(/<a\b[^>]*href="([^"]+)"[^>]*>([\s\S]*?)<\/a>/g)];
    const beta = links.filter(([, href]) => href.includes('testflight.apple.com'));
    assert.equal(beta.length, 1);
    assert.equal(beta[0][1], invitation);
    assert.equal(beta[0][2].replace(/<[^>]*>|↗/g, '').trim(), 'Join the macOS beta');
    assert.match(html.replace(/<[^>]*>/g, ''), /Windows\s+coming soon/i);
    assert.doesNotMatch(html, /Ousia is in development|Ask about availability/);
  }
  assert.match(page, /<h2[^>]*>Ousia for Windows<\/h2>\s*<p>Coming soon to the Microsoft Store\.<\/p>/);
});

test('the product footer divides its width equally among three destinations', () => {
  const footer = page.match(/<footer\b[^>]*>([\s\S]*?)<\/footer>/)[1];
  const links = [...footer.matchAll(/<a\b[^>]*href="([^"]+)"[^>]*>([\s\S]*?)<\/a>/g)];
  assert.deepEqual(links.map(([, href, label]) => [label, href]), [
    ['Privacy', 'https://ousia-labs.com/ousia/privacy/'],
    ['Support', 'https://ousia-labs.com/ousia/support/'],
    ['Contact', 'mailto:hello@ousia-labs.com'],
  ]);
  assert.match(css, /\.site-footer nav\s*\{[^}]*grid-template-columns: repeat\(3, minmax\(0, 1fr\)\)/);
});

test('the product page keeps GitHub and canonical links', () => {
  assert.ok(page.includes('href="https://github.com/ousia-labs/ousia"'));
  assert.doesNotMatch(page, /noindex|nofollow/);
  assert.ok(page.includes('rel="canonical" href="https://ousia-labs.com/ousia/"'));
  assert.doesNotMatch(page, /Moving out of the city|Think in Writing|ChatGPT subscription|<form\b|download=/);
});

test('one concise audience list serves desktop and mobile', () => {
  const audience = page.match(/<div class="audience"[^>]*>([\s\S]*?)<\/div>/);
  assert.ok(audience);
  const labels = [...audience[1].matchAll(/<li>([^<]+)<\/li>/g)].map(([, label]) => label);
  assert.deepEqual(labels, ['Research', 'Journalism', 'Policy', 'Essays']);
});

test('responsive, keyboard, reduced-motion, and forced-colour treatments are present', () => {
  assert.match(css, /max-width: 800px/);
  assert.match(css, /max-width: 480px/);
  assert.match(css, /:focus-visible/);
  assert.match(css, /prefers-reduced-motion: reduce/);
  assert.match(css, /forced-colors: active/);
  assert.match(page, /class="skip-link"/);
});

test('font and icon are local assets and the software metadata matches the macOS beta', () => {
  assert.match(page, /href="\/assets\/ousia-ring\.svg"/);
  assert.match(css, /url\('\/assets\/geist-latin\.woff2'\)/);
  const scripts = [...page.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/g)];
  assert.equal(scripts.length, 1);
  const [, attrs, content] = scripts[0];
  assert.equal(attrs.trim(), 'type="application/ld+json"');
  const app = JSON.parse(content);
  assert.equal(app['@type'], 'SoftwareApplication');
  assert.equal(app.operatingSystem, 'macOS');
  assert.equal(app.downloadUrl, invitation);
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
