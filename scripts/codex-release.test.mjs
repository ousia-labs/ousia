import assert from 'node:assert/strict';
import { test } from 'node:test';
import { releaseTag, validateRelease } from './codex-release.mjs';

test('public release checks reject patched, dirty, and unpinned dependencies', () => {
  const revision = 'a'.repeat(40);
  const gitlink = `160000 ${revision} 0\tcodex\n`;
  const tag = releaseTag('[workspace.package]\nversion = "0.172.0"\n');
  assert.equal(tag, 'rust-v0.172.0');
  assert.deepEqual(validateRelease(tag, revision, revision, '', gitlink), { tag, revision });
  assert.throws(() => validateRelease(tag, 'b'.repeat(40), revision, '', gitlink), /without local commits/);
  assert.throws(() => validateRelease(tag, revision, revision, ' M file', gitlink), /unmodified/);
  assert.throws(() => validateRelease(tag, revision, revision, '?? file', gitlink), /unmodified/);
  assert.throws(() => validateRelease(tag, revision, revision, '', ''), /gitlink/);
  assert.throws(() => releaseTag('[workspace.package]\nversion = "0.0.0-dev"'), /stable/);
});
