// Functional Markdown/TipTap check with isolated data; no visual testing.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { body, fixture, replace, flush, saved } from './editor-interaction-helpers.mjs';

const bundle = JSON.parse(readFileSync(new URL('../src-tauri/src/document/welcome_bundle.json', import.meta.url)));
test('the linked introduction keeps headings, bold perspectives, lists, and links through TipTap', () => fixture(async page => {
  await replace(page, bundle.content);
  const structure = await body(page).evaluate(root => ({
    headings: [...root.querySelectorAll('h2')].map(heading => heading.textContent),
    perspectives: [...root.querySelectorAll('li strong')].map(label => label.textContent),
    links: [...root.querySelectorAll('a')].map(link => link.getAttribute('href')),
  }));
  assert.deepEqual(structure.headings, ['Overview', 'Exploring feedback', 'Guided revision',
    'Choosing a model', 'Creating a branch']);
  assert.deepEqual(structure.perspectives, ['Purpose', 'Form', 'Material', 'Mechanism', 'Coherence', 'Cohesion']);
  assert.equal(structure.links.length, 12);
  const roundTrip = await body(page).evaluate(async root => {
    const { editorHtmlToMarkdown, markdownToEditorHtml } = await import('/src/draft/markdown.ts');
    const markdown = editorHtmlToMarkdown(root.innerHTML);
    const parsed = new DOMParser().parseFromString(markdownToEditorHtml(markdown), 'text/html');
    return { text: parsed.body.textContent,
      originalText: root.textContent,
      links: [...parsed.querySelectorAll('a')].map(link => link.getAttribute('href')) };
  });
  assert.equal(roundTrip.text, roundTrip.originalText);
  assert.deepEqual(roundTrip.links, structure.links);
  await flush(page);
  assert.equal((await saved(page)).content, bundle.content, 'Opening the intro must not rewrite its source.');
}));
