# Ousia Design

Current design documentation mirrors the code it describes:

- `src/` documents the React frontend.
- `src-tauri/` documents the native desktop application.
- `crates/` documents locally maintained Rust crates used by the application.
- `marketing/` documents the maintained marketing website.

Each source file has one document at the same relative path with its source
suffix replaced by `.md`. The document states what the file owns, why that
boundary exists, and how it works.

`research/` contains non-authoritative investigations and operational notes.
`implementation/` holds local numbered delivery slices. New slice files are
ignored, and the directory is excluded from Git archives. These notes are not
part of the public source snapshot. Neither directory mirrors source files.

Generated crate output, lockfiles, and third-party reference material are not
mirrored.

Codex is a pristine public upstream submodule, pinned to its official release
tag. It has no local source changes or design mirrors. The mirror and release
checks verify its package version, tag, gitlink, and clean working tree.

Run `npm run test:design` to verify all mirrors.
