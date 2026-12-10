import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn, spawnSync } from "node:child_process";
import { codexV8Environment, rustTarget } from "./codex-v8.mjs";
import { checkCodexRelease } from "./codex-release.mjs";

const scriptDir = dirname(fileURLToPath(import.meta.url));
const repositoryRoot = resolve(scriptDir, "..");
const args = process.argv.slice(2);
normalizeMacLocale(process.env);
const env = { ...process.env };
loadDotEnv(join(repositoryRoot, ".env"), env);
const targetIndex = args.indexOf("--target");
const target = targetIndex >= 0 ? args[targetIndex + 1] : args.find((arg) => arg.startsWith("--target="))?.slice(9);
if (["dev", "build"].includes(args[0])) {
  checkCodexRelease(repositoryRoot);
  Object.assign(env, codexV8Environment(repositoryRoot, target ?? rustTarget()));
}

// Tauri builds all binaries for packaging, but `dev` only runs default-run.
// Build the sibling that upstream Codex discovers before starting the watcher.
if (args[0] === "dev") {
  const helperArgs = ["build", "--manifest-path", "src-tauri/Cargo.toml", "--locked", "--bin", "codex-code-mode-host"];
  if (args.includes("--release")) helperArgs.push("--release");
  if (target) helperArgs.push("--target", target);
  const built = spawnSync("cargo", helperArgs, { cwd: repositoryRoot, env, stdio: "inherit" });
  if (built.error || built.status !== 0) process.exit(built.status ?? 1);
}

const tauriCli = join(
  repositoryRoot,
  "node_modules",
  "@tauri-apps",
  "cli",
  "tauri.js",
);
const child = spawn(process.execPath, [tauriCli, ...args], {
  cwd: repositoryRoot,
  env,
  stdio: "inherit",
});

child.on("error", (error) => {
  console.error(`Failed to start the Tauri CLI: ${error.message}`);
  process.exit(1);
});
child.on("exit", (code) => process.exit(code ?? 1));

function loadDotEnv(path, target) {
  if (!existsSync(path)) return;
  const content = readFileSync(path, "utf8");
  for (const line of content.split(/\r?\n/)) {
    const entry = parseEnvLine(line);
    if (!entry) continue;
    const [key, value] = entry;
    if (target[key] === undefined) {
      target[key] = value;
    }
  }
}

function parseEnvLine(line) {
  const trimmed = line.trim();
  if (!trimmed || trimmed.startsWith("#")) return null;
  const normalized = trimmed.startsWith("export ")
    ? trimmed.slice("export ".length).trimStart()
    : trimmed;
  const equalsIndex = normalized.indexOf("=");
  if (equalsIndex <= 0) return null;
  const key = normalized.slice(0, equalsIndex).trim();
  if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) return null;
  const rawValue = normalized.slice(equalsIndex + 1).trim();
  return [key, parseEnvValue(rawValue)];
}

function parseEnvValue(rawValue) {
  if (
    (rawValue.startsWith('"') && rawValue.endsWith('"')) ||
    (rawValue.startsWith("'") && rawValue.endsWith("'"))
  ) {
    return rawValue.slice(1, -1);
  }
  const commentIndex = rawValue.search(/\s#/);
  return (commentIndex >= 0 ? rawValue.slice(0, commentIndex) : rawValue).trim();
}

function normalizeMacLocale(target) {
  if (process.platform !== "darwin") return;
  for (const key of ["LANG", "LC_ALL", "LC_CTYPE"]) {
    if (target[key] === "C.UTF-8" || target[key] === "C.utf8") {
      target[key] = "en_US.UTF-8";
    }
  }
}
