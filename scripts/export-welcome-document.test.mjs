import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { welcomeBundle } from './export-welcome-document.mjs';
import { applySourceEdits, sourceParagraphs, welcomeNavigation } from './welcome-navigation.mjs';

const labels = ['Purpose', 'Form', 'Material', 'Mechanism', 'Coherence', 'Cohesion'];
const blocks = [
  'Café — welcome.',
  'Read the overview, select a feedback marker, or open guided revision.',
  '## Overview', 'An overview.', '## Exploring feedback',
  ...labels.map(label => `\\- **${label}** explains a perspective.`),
  '## Guided revision', 'Discuss revisions.', '## Choosing a model',
  'Choose the model.', '## Creating a branch', 'Copy your text.',
  'When ready, bring a text you want to understand better.', 'Robin',
];
const content = blocks.join('\n\n');
const formatted = content.replaceAll('\\- **', '- **').replaceAll('perspective.\n\n- **', 'perspective.\n- **');
function row() {
  return { title: 'Intro', source_text: content, draft_markdown: content,
    draft_hash: createHash('sha1').update(content).digest('hex'),
    inference_provider: 'openai', inference_model: 'model', generation_language: 'en',
    assessment_json: '{}', document_analysis_json: '{}',
    internal_analysis_json: JSON.stringify({ version: 17, sourceTitle: 'Intro', overview: 'Overview',
      guidedOpening: 'Opening', argumentAnalysis: { graph: { nodes: [] } }, expressionFindings: [],
      rawArgumentResponse: 'PRIVATE RAW RESPONSE', providerThread: 'PRIVATE THREAD' }),
    privateField: 'PRIVATE FIELD' };
}
const withoutLinks = text => text.replace(/\[([^\]]+)\]\(ousia:[^)]+\)/g, '$1');

test('export excludes diagnostics, local identities, and undeclared fields', () => {
  const result = welcomeBundle(row(), formatted, []);
  assert.equal(result.title, 'Intro');
  assert.equal(result.overview, 'Overview');
  assert.equal(result.guidedOpening, 'Opening');
  assert.ok(!JSON.stringify(result).includes('PRIVATE'));
  assert.equal(withoutLinks(result.content), formatted);
  assert.ok(result.content.includes(blocks[1]));
});

test('removing the sentence links preserves paragraph grounding and all other links', () => {
  const plain = welcomeNavigation(content, formatted).content;
  const source = plain.replace(blocks[1], '[Read the overview](ousia:overview), '
    + '[select a feedback marker](ousia:feedback), or [open guided revision](ousia:guided).');
  const next = welcomeNavigation(source, source);
  assert.equal(next.content, plain);
  sourceParagraphs(source).forEach((paragraph, index) => {
    const rebased = next.span(paragraph);
    assert.equal(withoutLinks(Buffer.from(next.content).subarray(rebased.start, rebased.end).toString()),
      withoutLinks(paragraph.text));
    assert.equal(next.paragraphMap[index], index);
  });
});

test('export rejects changed wording, corrupted source, title, and missing opening', () => {
  assert.throws(() => welcomeBundle(row(), `${formatted} changed`, []));
  assert.throws(() => welcomeBundle({ ...row(), title: 'Other title' }, formatted, []));
  assert.throws(() => welcomeBundle({ ...row(), draft_hash: 'wrong' }, formatted, []));
  assert.throws(() => welcomeBundle({ ...row(), draft_markdown: 'wrong' }, formatted, []));
  const source = row();
  source.internal_analysis_json = JSON.stringify({ sourceTitle: 'Intro', overview: 'Overview' });
  assert.throws(() => welcomeBundle(source, formatted, []));
});

test('list formatting preserves every paragraph target including later paragraphs', () => {
  const linked = welcomeNavigation(content, formatted);
  assert.equal(linked.paragraphs.length, blocks.length - 5);
  for (let oldIndex = 0; oldIndex < blocks.length; oldIndex++) {
    const expected = oldIndex < 6 ? oldIndex : oldIndex <= 10 ? 5 : oldIndex - 5;
    assert.equal(linked.paragraphMap[oldIndex], expected);
    assert.equal(linked.prose(`[Passage](ousia-paragraph:paragraph-${oldIndex + 1})`),
      `[Passage](ousia-paragraph:paragraph-${expected + 1})`);
    const old = sourceParagraphs(content)[oldIndex];
    const next = linked.span(old);
    assert.equal(withoutLinks(Buffer.from(linked.content).subarray(next.start, next.end).toString()),
      old.text.replace('\\- **', '- **'));
  }
  assert.throws(() => linked.prose('[Missing](ousia-paragraph:paragraph-1000)'));
  assert.equal(welcomeNavigation(linked.content, linked.content).content, linked.content);
});

test('UTF-8 spans keep the same words before, across, and after inserted markup', () => {
  const linked = welcomeNavigation(content, content);
  for (const phrase of ['Café', 'welcome.', 'Overview', '**Purpose**',
    'bring a text you want to understand better', 'Robin', content]) {
    const start = Buffer.byteLength(content.slice(0, content.indexOf(phrase)));
    const next = linked.span({ start, end: start + Buffer.byteLength(phrase) });
    assert.equal(withoutLinks(Buffer.from(linked.content).subarray(next.start, next.end).toString()), phrase);
  }
  assert.throws(() => applySourceEdits('é', [{ start: 1, end: 1, text: '[' }]));
  assert.throws(() => applySourceEdits('abcd', [
    { start: 0, end: 3, text: '' }, { start: 2, end: 4, text: '' },
  ]));
});

test('export rebases graph spans with navigation and formatting without rewriting judgments', () => {
  const source = row();
  const payload = JSON.parse(source.internal_analysis_json);
  const paragraphs = sourceParagraphs(content);
  payload.argumentAnalysis.graph.nodes = paragraphs.map((p, index) => ({
    type: 'atom', id: `atom-${index}`, text: p.text, sourceSpans: [{ start: p.start, end: p.end }],
  }));
  source.internal_analysis_json = JSON.stringify(payload);
  const result = welcomeBundle(source, formatted, []);
  result.argumentAnalysis.graph.nodes.forEach((node, index) => {
    assert.equal(node.text, payload.argumentAnalysis.graph.nodes[index].text);
    const span = node.sourceSpans[0];
    assert.equal(withoutLinks(Buffer.from(result.content).subarray(span.start, span.end).toString()),
      paragraphs[index].text.replace('\\- **', '- **'));
  });
});

test('release resource includes only the introduction and portable analysis', () => {
  const bundle = JSON.parse(readFileSync(new URL('../src-tauri/src/document/welcome_bundle.json', import.meta.url)));
  assert.equal(bundle.formatVersion, 1);
  assert.equal(bundle.title, 'Ousia - Get to the Substance');
  assert.equal(bundle.feedback.length, 6);
  assert.equal(bundle.provenance.model, 'gpt-6-astra');
  assert.deepEqual(bundle.feedback.map(entry => entry.item.cause ?? entry.item.documentKind).sort(),
    ['coherence', 'cohesion', 'how', 'needs', 'what', 'why']);
  assert.equal(sourceParagraphs(bundle.content).length, 23);
  assert.ok(bundle.content.includes(blocks[1]));
  assert.ok(bundle.argumentAnalysis.graph.nodes.length > 0);
  const json = JSON.stringify(bundle);
  for (const forbidden of ['rawArgumentResponse', 'rawDiagnosticResponse', 'rawExpressionResponse',
    'thread_id', 'binding_json', '7c576b7b-db95-4ae7-b3e6-0562a478fcd4', 'revealedMessageIds']) {
    assert.ok(!json.includes(forbidden), forbidden);
  }
});
