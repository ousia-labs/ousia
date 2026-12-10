import assert from 'node:assert/strict';
import test from 'node:test';
import { build } from 'esbuild';
import { analysisChangedNotice, analysisSourceChanged } from '../src/analysis/analysisSource.ts';

const source = { title: 'An idea', content: 'Original text.\n\n- First\n- Second' };
test('source comparison detects text, formatting, title and Unicode edits without mutating the source', () => {
  assert.equal(analysisSourceChanged(source, { ...source }), false);
  for (const current of [{ ...source, title: 'Another title' }, { ...source, content: 'New text.' },
    { ...source, content: source.content.replace('First', '**First**') }, { ...source, content: '新しい考え' }]) {
    assert.equal(analysisSourceChanged(source, current), true);
  }
  assert.equal(analysisSourceChanged(source, { ...source }), false);
  assert.equal(source.content, 'Original text.\n\n- First\n- Second');
});

const bundle = await build({ stdin: { contents: `
  import { createElement } from 'react';
  import { renderToStaticMarkup } from 'react-dom/server';
  import { AnalysisSourceNotice } from './src/analysis/AnalysisSourceNotice';
  export const render = props => renderToStaticMarkup(createElement(AnalysisSourceNotice, props));
`, resolveDir: process.cwd() }, bundle: true, write: false, platform: 'node', format: 'esm', jsx: 'automatic',
banner: { js: `import { createRequire } from 'node:module'; const require = createRequire(${JSON.stringify(`${process.cwd()}/package.json`)});` } });
const { render } = await import(`data:text/javascript;base64,${Buffer.from(bundle.outputFiles[0].text).toString('base64')}`);
test('the shared notice is brief, accessible, conditional and accepts localized copy', () => {
  assert.equal(render({ changed: false }), '');
  const html = render({ changed: true });
  assert.ok(html.includes('role="note"'));
  assert.ok(html.includes(analysisChangedNotice));
  assert.equal(html.split(analysisChangedNotice).length, 2);
  assert.ok(render({ changed: true, text: 'Tu documento ha cambiado.' }).includes('Tu documento ha cambiado.'));
});
