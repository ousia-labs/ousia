import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { join } from 'node:path';

export function checksumEntries(text) {
  const entries = new Map();
  for (const line of text.trim().split(/\r?\n/)) {
    const match = line.match(/^([a-f0-9]{64})\s+([^/\\\s]+)$/);
    if (!match || entries.has(match[2])) throw new Error('Invalid upstream V8 checksum manifest.');
    entries.set(match[2], match[1]);
  }
  return entries;
}

function valid(file, digest) {
  return existsSync(file) && createHash('sha256').update(readFileSync(file)).digest('hex') === digest;
}

function artifact(directory, name, digest, baseUrl) {
  const destination = join(directory, name);
  if (valid(destination, digest)) return destination;
  const temporary = `${destination}.${process.pid}.tmp`;
  try {
    execFileSync('curl', ['--disable', '--fail', '--silent', '--show-error', '--location',
      '--max-time', '120', `${baseUrl}/${name}`, '--output', temporary], { stdio: 'inherit' });
    if (!valid(temporary, digest)) throw new Error(`Upstream V8 checksum mismatch: ${name}`);
    renameSync(temporary, destination);
  } finally {
    rmSync(temporary, { force: true });
  }
  return destination;
}

// Same artifact pair and trust chain as upstream's setup-rusty-v8 CI action.
// No source changes or regenerated bindings inside the Codex dependency.
export function codexV8Environment(root, target) {
  const lock = readFileSync(join(root, 'codex/codex-rs/Cargo.lock'), 'utf8');
  const version = lock.match(/^name = "v8"\nversion = "(\d+\.\d+\.\d+)"/m)?.[1];
  if (!version) throw new Error('Cannot resolve the upstream V8 version.');
  const trusted = checksumEntries(readFileSync(join(root,
    `codex/third_party/v8/rusty_v8_${version.replaceAll('.', '_')}_release_manifests.sha256`), 'utf8'));
  const directory = join(root, 'src-tauri/target/codex-v8', version);
  mkdirSync(directory, { recursive: true });
  const baseUrl = `https://github.com/openai/codex/releases/download/rusty-v8-v${version}`;
  const targets = target === 'universal-apple-darwin' ? ['aarch64-apple-darwin', 'x86_64-apple-darwin'] : [target];
  for (const triple of targets) {
    const manifest = `rusty_v8_ptrcomp_sandbox_release_${triple}.sha256`;
    const digest = trusted.get(manifest);
    if (!digest) throw new Error(`Upstream Codex has no verified V8 artifacts for ${triple}.`);
    const checksums = checksumEntries(readFileSync(artifact(directory, manifest, digest, baseUrl), 'utf8'));
    const archive = triple.includes('windows') ? `rusty_v8_ptrcomp_sandbox_release_${triple}.lib.gz` : `librusty_v8_ptrcomp_sandbox_release_${triple}.a.gz`;
    const binding = `src_binding_ptrcomp_sandbox_release_${triple}.rs`;
    if (checksums.size !== 2 || !checksums.has(archive) || !checksums.has(binding)) {
      throw new Error('Upstream V8 manifest must contain exactly the archive and binding.');
    }
    for (const name of [archive, binding]) artifact(directory, name, checksums.get(name), baseUrl);
  }
  // A verified flat mirror lets Cargo select the right pair for each architecture,
  // including Tauri's universal builds. The V8 build script fails closed.
  return { RUSTY_V8_MIRROR: directory, RUSTY_V8_MIRROR_FALLBACK: '0' };
}

export function rustTarget() {
  const version = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
  const target = version.match(/^host: (.+)$/m)?.[1];
  if (!target) throw new Error('Cannot identify the installed Rust host target.');
  return target;
}
