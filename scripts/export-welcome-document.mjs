import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { linkWelcomeBundle } from './welcome-navigation.mjs';

export function welcomeBundle(row, content, feedback) {
  assert.equal(createHash('sha1').update(row.source_text).digest('hex'), row.draft_hash);
  assert.equal(row.draft_markdown, row.source_text);
  const payload = JSON.parse(row.internal_analysis_json);
  assert.equal(payload.sourceTitle, row.title);
  assert.ok(payload.overview?.trim() && payload.guidedOpening?.trim(), 'The prepared openings are required.');
  const portable = {
    formatVersion: 1,
    analysisVersion: payload.version,
    title: row.title,
    content: row.source_text,
    provenance: { provider: row.inference_provider, model: row.inference_model },
    language: row.generation_language,
    assessment: JSON.parse(row.assessment_json),
    documentAnalysis: JSON.parse(row.document_analysis_json),
    overview: payload.overview,
    guidedOpening: payload.guidedOpening,
    argumentAnalysis: payload.argumentAnalysis,
    expressionFindings: payload.expressionFindings,
    feedback: feedback.map((entry, index) => {
      const dependencies = JSON.parse(entry.dependency_json);
      return {
        item: {
          id: `bundled-feedback-${index + 1}`, snapshotId: 'bundled',
          scope: entry.scope, layer: entry.layer, documentKind: entry.document_kind,
          argumentKind: entry.argument_kind, expressionKind: entry.expression_kind,
          cause: entry.cause, finding: entry.finding, explanation: entry.explanation,
          question: entry.question, risk: entry.risk, verificationMode: entry.verification_mode,
          rank: entry.rank, status: 'active',
          anchor: entry.anchor_json ? JSON.parse(entry.anchor_json) : null,
          dependencies, createdAt: '', updatedAt: '',
        },
        dependencies, argumentWeight: entry.argument_weight,
      };
    }),
  };
  return linkWelcomeBundle(portable, content).bundle;
}

export function exportWelcome(args) {
  assert.equal(args.length, 4, 'Expected: database document-id draft.md output.json');
  const [database, documentId, draft, output] = args;
  assert.match(documentId, /^[0-9a-f-]{36}$/i);
  const query = (sql) => JSON.parse(execFileSync('sqlite3', ['-readonly', '-json', database, sql], {
    encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  }) || '[]');
  const [row] = query(`SELECT d.title, s.*, a.assessment_json, a.draft_markdown
    FROM documents d JOIN analysis_snapshots s ON d.current_analysis_snapshot_id = s.id
    JOIN assessment_runs a ON s.assessment_run_id = a.id AND a.document_id = d.id
    WHERE d.id = '${documentId}' AND s.document_id = d.id`);
  assert.ok(row, 'The introduction needs a selected completed analysis.');
  assert.match(row.id, /^[0-9a-z:-]+$/i);
  const feedback = query(`SELECT * FROM feedback_items WHERE snapshot_id = '${row.id}' ORDER BY rank, id`);
  const bundle = welcomeBundle(row, readFileSync(draft, 'utf8'), feedback);
  // This is a generated resource, not a copy of the application database.
  writeFileSync(output, `${JSON.stringify(bundle)}\n`);
  console.log(`Exported introduction with ${feedback.length} feedback items; no chats or provider bindings.`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  exportWelcome(process.argv.slice(2));
}
