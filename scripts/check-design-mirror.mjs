import { checkCodexRelease } from "./codex-release.mjs";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const requestedTarget = process.argv[2] ?? "all";
const targetNames = ["src", "src-tauri", "crates", "codex", "marketing"];
const targets = requestedTarget === "all" ? targetNames : [requestedTarget];

if (targets.some((target) => !targetNames.includes(target))) {
  throw new Error(
    `Usage: node scripts/check-design-mirror.mjs [${["all", ...targetNames].join("|")}]`,
  );
}

function filesBelow(root, ignoredDirectories = new Set()) {
  return fs.readdirSync(root, { withFileTypes: true }).flatMap((entry) => {
    if (entry.isDirectory() && ignoredDirectories.has(entry.name)) {
      return [];
    }
    const absolute = path.join(root, entry.name);
    return entry.isDirectory()
      ? filesBelow(absolute, ignoredDirectories)
      : [absolute];
  });
}

function designPath(sourcePath) {
  if (sourcePath.endsWith(".d.ts")) {
    return `${sourcePath.slice(0, -5)}.md`;
  }
  const extension = path.extname(sourcePath);
  return extension
    ? `${sourcePath.slice(0, -extension.length)}.md`
    : `${sourcePath}.md`;
}

function markdownFiles(root) {
  if (!fs.existsSync(root)) {
    return [];
  }
  return filesBelow(root)
    .filter((file) => path.extname(file) === ".md")
    .map((file) => path.relative(root, file))
    .sort();
}

function localCodexSources() {
  checkCodexRelease(repoRoot);
  // Pristine third-party source has no Ousia design mirrors.
  return [];
}

function sourceFiles(target) {
  if (target === "codex") {
    return localCodexSources();
  }

  const root = path.join(repoRoot, target);
  if (target === "src-tauri") {
    return filesBelow(root, new Set(["gen", "target"]))
      .filter((file) => [".rs", ".js"].includes(path.extname(file)))
      .map((file) => path.relative(root, file))
      .sort();
  }
  if (target === "src") {
    return filesBelow(root)
      .filter((file) => [".css", ".ts", ".tsx"].includes(path.extname(file)))
      .map((file) => path.relative(root, file))
      .sort();
  }
  if (target === "crates") {
    return filesBelow(root, new Set(["reference", "target"]))
      .filter((file) =>
        path.extname(file) === ".rs" ||
        ["Cargo.toml", "README.md"].includes(path.basename(file)),
      )
      .map((file) => path.relative(root, file))
      .sort();
  }

  return filesBelow(root, new Set(["captures", "dist"]))
    .filter((file) => !file.includes(`${path.sep}public${path.sep}assets${path.sep}`))
    .filter((file) => {
      const relative = path.relative(root, file);
      return (
        path.basename(file) === "_headers" ||
        [".css", ".html", ".js", ".txt", ".xml"].includes(
          path.extname(relative),
        )
      );
    })
    .map((file) => path.relative(root, file))
    .sort();
}

let failed = false;
if (requestedTarget === "all") {
  const allowedEntries = new Set([
    "README.md",
    "codex",
    "crates",
    "implementation",
    "marketing",
    "research",
    "src",
    "src-tauri",
  ]);
  const unexpectedEntries = fs
    .readdirSync(path.join(repoRoot, "design"))
    .filter((entry) => entry !== ".DS_Store" && !allowedEntries.has(entry))
    .sort();
  if (unexpectedEntries.length) {
    failed = true;
    console.error(
      `design: unexpected top-level entries:\n${unexpectedEntries.map((entry) => `- ${entry}`).join("\n")}`,
    );
  }
}

for (const target of targets) {
  const expected = sourceFiles(target).map(designPath);
  const designRoot = path.join(repoRoot, "design", target);
  const actual = markdownFiles(designRoot);
  const expectedSet = new Set(expected);
  const actualSet = new Set(actual);
  const missing = expected.filter((file) => !actualSet.has(file));
  const orphaned = actual.filter((file) => !expectedSet.has(file));
  const incomplete = actual.filter((file) => {
    const contents = fs.readFileSync(path.join(designRoot, file), "utf8");
    return !["## What", "## Why", "## How"].every((heading) =>
      contents.includes(heading),
    );
  });

  if (missing.length || orphaned.length || incomplete.length) {
    failed = true;
    if (missing.length) {
      console.error(
        `${target}: missing design files:\n${missing.map((file) => `- ${file}`).join("\n")}`,
      );
    }
    if (orphaned.length) {
      console.error(
        `${target}: orphaned design files:\n${orphaned.map((file) => `- ${file}`).join("\n")}`,
      );
    }
    if (incomplete.length) {
      console.error(
        `${target}: design files missing What, Why, or How:\n${incomplete.map((file) => `- ${file}`).join("\n")}`,
      );
    }
  } else {
    console.log(`${target}: design mirror matches ${expected.length} source files.`);
  }
}

if (failed) {
  process.exitCode = 1;
}
