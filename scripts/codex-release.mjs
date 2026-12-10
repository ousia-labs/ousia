import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

export function releaseTag(manifest) {
  const version = manifest.match(/^\[workspace\.package\]\s*\nversion = "(\d+\.\d+\.\d+)"/m)?.[1];
  if (!version) throw new Error('Codex must declare a stable upstream package version.');
  return `rust-v${version}`;
}

export function validateRelease(tag, revision, tagRevision, status, gitlink) {
  if (revision.trim() !== tagRevision.trim()) throw new Error(`Codex must be exactly ${tag}, without local commits.`);
  if (status.trim()) throw new Error('Codex must be unmodified, including untracked files.');
  const pinned = gitlink.match(/^160000 ([0-9a-f]{40}) 0\tcodex\s*$/)?.[1];
  if (pinned !== revision.trim()) throw new Error('Stage the official Codex gitlink before checking the release.');
  return { tag, revision: revision.trim() };
}

export function checkCodexRelease(root) {
  const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  if (git('config', '--file', '.gitmodules', '--get', 'submodule.codex.url').trim()
      !== 'https://github.com/openai/codex.git') {
    throw new Error('Codex must use the public OpenAI upstream submodule URL.');
  }
  const tag = releaseTag(readFileSync(join(root, 'codex/codex-rs/Cargo.toml'), 'utf8'));
  return validateRelease(tag, git('-C', 'codex', 'rev-parse', 'HEAD'),
    git('-C', 'codex', 'rev-parse', `${tag}^{commit}`),
    git('-C', 'codex', 'status', '--porcelain', '--untracked-files=all'),
    git('ls-files', '--stage', 'codex'));
}
