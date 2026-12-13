import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { codexV8Environment, rustTarget } from './codex-v8.mjs';
import { checkCodexRelease } from './codex-release.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
checkCodexRelease(root);
const target = resolve(root, process.env.CARGO_TARGET_DIR ?? 'src-tauri/target');
const helper = `codex-code-mode-host${process.platform === 'win32' ? '.exe' : ''}`;
const env = { ...process.env, ...codexV8Environment(root, rustTarget()) };
function cargo(args) {
  const result = spawnSync('cargo', args, { cwd: root, stdio: 'inherit', env });
  if (result.error || result.status !== 0) process.exit(result.status ?? 1);
}

cargo(['build', '--manifest-path', 'src-tauri/Cargo.toml', '--locked', '--bin', 'codex-code-mode-host', '--target-dir', target]);
// Upstream resolves its worker beside the running executable, including Rust's
// test harness in deps/. Use exactly the desktop helper, not a tool stub.
mkdirSync(join(target, 'debug/deps'), { recursive: true });
copyFileSync(join(target, 'debug', helper), join(target, 'debug/deps', helper));
// Seed this standalone workspace's ignored lockfile with the desktop versions.
// Fresh resolution can mix incompatible Rama releases. Cargo adds test-only deps.
copyFileSync(join(root, 'src-tauri/Cargo.lock'), join(root, 'crates/inference/Cargo.lock'));
const base = ['test', '--manifest-path', 'crates/inference/Cargo.toml', '--target-dir', target, '--lib'];
cargo([...base, '--', '--test-threads=1']);
for (const filter of ['concurrent_callers_share_one_contained_runtime', 'catalog_runtime_tests', 'runtime_tests::persistent_', 'cycle_runtime_tests', 'wire_runtime_tests', 'tool_runtime_tests']) {
  cargo([...base, filter, '--', '--ignored', '--test-threads=1']);
}
