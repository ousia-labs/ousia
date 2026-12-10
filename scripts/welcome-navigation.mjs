import assert from 'node:assert/strict';

const perspectives = [
  ['Purpose', 'why'], ['Form', 'what'], ['Material', 'needs'],
  ['Mechanism', 'how'], ['Coherence', 'coherence'], ['Cohesion', 'cohesion'],
];
const headings = [
  ['Overview', 'overview'], ['Exploring feedback', 'feedback'],
  ['Guided revision', 'guided'], ['Choosing a model', 'settings'],
  ['Creating a branch', 'new-branch'],
];

function uniqueIndex(source, text) {
  const index = source.indexOf(text);
  assert.ok(index >= 0 && source.indexOf(text, index + text.length) < 0,
    `Expected exactly one introduction label: ${text}`);
  return index;
}

// Edits use UTF-8 byte offsets, just like persisted Rust source spans.
export function applySourceEdits(source, edits) {
  const bytes = Buffer.from(source);
  const ordered = edits.toSorted((a, b) => a.start - b.start || a.end - b.end);
  let cursor = 0;
  const parts = [];
  for (const edit of ordered) {
    assert.ok(edit.start >= cursor && edit.end >= edit.start && edit.end <= bytes.length);
    assert.equal(Buffer.from(bytes.subarray(0, edit.start).toString()).length, edit.start);
    assert.equal(Buffer.from(bytes.subarray(0, edit.end).toString()).length, edit.end);
    parts.push(bytes.subarray(cursor, edit.start), Buffer.from(edit.text));
    cursor = edit.end;
  }
  parts.push(bytes.subarray(cursor));
  const text = Buffer.concat(parts).toString();
  const offset = (position) => {
    assert.ok(Number.isInteger(position) && position >= 0 && position <= bytes.length);
    let delta = 0;
    for (const edit of ordered) {
      if (position < edit.start) break;
      if (edit.start === edit.end) {
        // Closing markup belongs to a span ending here; opening markup does not.
        if (position > edit.start || edit.closing) delta += Buffer.byteLength(edit.text);
      } else if (position >= edit.end) {
        delta += Buffer.byteLength(edit.text) - (edit.end - edit.start);
      } else {
        assert.equal(edit.text, '', 'A source span cannot split replaced text.');
        return edit.start + delta;
      }
    }
    return position + delta;
  };
  const span = ({ start, end }) => {
    assert.ok(start < end && bytes.subarray(start, end).toString().trim());
    const result = { start: offset(start), end: offset(end) };
    assert.ok(result.start < result.end);
    return result;
  };
  return { text, span };
}

function byteOffset(source, index) { return Buffer.byteLength(source.slice(0, index)); }

function listFormatting(source) {
  const edits = [];
  for (const [index, [label]] of perspectives.entries()) {
    const start = uniqueIndex(source, `\\- **${label}**`);
    edits.push({ start: byteOffset(source, start), end: byteOffset(source, start + 1), text: '' });
    if (index < perspectives.length - 1) {
      const end = source.indexOf('\n\n', start);
      assert.ok(end > start);
      assert.ok(source.slice(end + 2).startsWith(`\\- **${perspectives[index + 1][0]}**`));
      edits.push({ start: byteOffset(source, end), end: byteOffset(source, end + 1), text: '' });
    }
  }
  return applySourceEdits(source, edits);
}

export function sourceParagraphs(source) {
  let cursor = 0;
  return source.split('\n\n').flatMap(block => {
    const base = cursor;
    cursor += Buffer.byteLength(block) + 2;
    const text = block.trim();
    if (!text) return [];
    const start = base + byteOffset(block, block.indexOf(text));
    return [{ start, end: start + Buffer.byteLength(text), text }];
  });
}

// Only the agreed six-item list formatting and explicit navigation insertions
// are accepted. Wording changes must never be passed off as the analyzed source.
export function welcomeNavigation(source, draft) {
  const formatting = source === draft ? applySourceEdits(source, []) : listFormatting(source);
  assert.equal(formatting.text, draft, 'The introduction has wording changes after its analysis.');
  const edits = [];
  const actions = [...headings.map(([, action]) => action),
    ...perspectives.map(([, cause]) => `feedback:${cause}`), 'new-document'];
  const alreadyLinked = actions.every(action => draft.includes(`](ousia:${action})`));
  function link(label, action, selector = label, inside = 0) {
    const index = uniqueIndex(draft, selector) + inside;
    assert.equal(draft.slice(index, index + label.length), label);
    const start = byteOffset(draft, index);
    const end = byteOffset(draft, index + label.length);
    edits.push({ start, end: start, text: '[' });
    edits.push({ start: end, end, text: `](ousia:${action})`, closing: true });
  }
  if (!alreadyLinked) {
    for (const [label, action] of headings) link(label, action, `## ${label}\n`, 3);
    // TipTap serializes its link mark outside the bold mark.
    for (const [label, cause] of perspectives) link(`**${label}**`, `feedback:${cause}`);
    link('bring a text you want to understand better', 'new-document');
  }
  // The introductory navigation sentence is plain text; its section headings link.
  for (const [label, action] of [
    ['Read the overview', 'overview'], ['select a feedback marker', 'feedback'],
    ['open guided revision', 'guided'],
  ]) {
    const markup = `[${label}](ousia:${action})`;
    if (!draft.includes(markup)) continue;
    const index = uniqueIndex(draft, markup);
    edits.push({ start: byteOffset(draft, index), end: byteOffset(draft, index + 1), text: '' });
    edits.push({ start: byteOffset(draft, index + label.length + 1),
      end: byteOffset(draft, index + markup.length), text: '' });
  }
  const linked = applySourceEdits(draft, edits);
  const span = original => linked.span(formatting.span(original));
  const paragraphs = sourceParagraphs(linked.text);
  const paragraphMap = sourceParagraphs(source).map(original => {
    const next = span(original);
    const index = paragraphs.findIndex(p => p.start <= next.start && next.start < p.end);
    assert.ok(index >= 0 && next.end <= paragraphs[index].end,
      'Navigation must not split an analyzed paragraph.');
    return index;
  });
  const prose = text => text.replace(/\]\(ousia-paragraph:paragraph-(\d+)\)/g, (_match, number) => {
    const index = paragraphMap[Number(number) - 1];
    assert.notEqual(index, undefined, 'Unknown analysis paragraph reference.');
    return `](ousia-paragraph:paragraph-${index + 1})`;
  });
  return { content: linked.text, span, paragraphs, paragraphMap, prose };
}

function mapProse(value, prose) {
  if (typeof value === 'string') return prose(value);
  if (Array.isArray(value)) return value.map(entry => mapProse(entry, prose));
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([key, entry]) => [key, mapProse(entry, prose)]));
  }
  return value;
}

export function linkWelcomeBundle(bundle, draft) {
  const navigation = welcomeNavigation(bundle.content, draft);
  const result = mapProse(structuredClone(bundle), navigation.prose);
  result.content = navigation.content;
  for (const node of result.argumentAnalysis.graph.nodes) {
    if (node.type === 'atom') node.sourceSpans = node.sourceSpans.map(navigation.span);
  }
  const bytes = Buffer.from(result.content);
  for (const entry of result.feedback) {
    const anchor = entry.item.anchor;
    if (!anchor) continue;
    Object.assign(anchor, navigation.span(anchor));
    anchor.quote = bytes.subarray(anchor.start, anchor.end).toString();
    anchor.prefix = [...bytes.subarray(0, anchor.start).toString()].slice(-80).join('');
    anchor.suffix = [...bytes.subarray(anchor.end).toString()].slice(0, 80).join('');
    anchor.paragraphIndex = navigation.paragraphMap[anchor.paragraphIndex];
  }
  for (const finding of result.expressionFindings) {
    finding.paragraphIndex = navigation.paragraphMap[finding.paragraphIndex];
  }
  return { bundle: result, navigation };
}
