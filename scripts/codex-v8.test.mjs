import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { checksumEntries, codexV8Environment } from './codex-v8.mjs';

test('V8 checksum manifests reject traversal, duplicates, and invalid digests', () => {
  const digest = 'a'.repeat(64);
  assert.equal(checksumEntries(`${digest}  file\r\n`).get('file'), digest);
  for (const name of ['../file', 'folder/file', 'folder\\file']) {
    assert.throws(() => checksumEntries(`${digest}  ${name}`), /Invalid/);
  }
  assert.throws(() => checksumEntries(`${digest}  file\n${digest}  file`), /Invalid/);
  assert.throws(() => checksumEntries('invalid file'), /Invalid/);
});

test('cached V8 archive and bindings are verified against the release trust chain', () => {
  const root = mkdtempSync(join(tmpdir(), 'ousia-v8-test-'));
  const write = (file, text) => {
    const path = join(root, file);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
    return createHash('sha256').update(text).digest('hex');
  };
  try {
    write('codex/codex-rs/Cargo.lock', '[[package]]\nname = "v8"\nversion = "1.2.3"\n');
    const triple = 'aarch64-apple-darwin';
    const archive = `librusty_v8_ptrcomp_sandbox_release_${triple}.a.gz`;
    const binding = `src_binding_ptrcomp_sandbox_release_${triple}.rs`;
    const manifest = `rusty_v8_ptrcomp_sandbox_release_${triple}.sha256`;
    const cache = 'src-tauri/target/codex-v8/1.2.3';
    const archiveHash = write(`${cache}/${archive}`, 'fixture archive');
    const bindingHash = write(`${cache}/${binding}`, 'fixture binding');
    const manifestHash = write(`${cache}/${manifest}`, `${archiveHash}  ${archive}\n${bindingHash}  ${binding}\n`);
    write('codex/third_party/v8/rusty_v8_1_2_3_release_manifests.sha256', `${manifestHash}  ${manifest}\n`);
    assert.deepEqual(codexV8Environment(root, triple), {
      RUSTY_V8_MIRROR: join(root, cache), RUSTY_V8_MIRROR_FALLBACK: '0',
    });
    assert.throws(() => codexV8Environment(root, 'unsupported'), /no verified/);
  } finally { rmSync(root, { recursive: true, force: true }); }
});
