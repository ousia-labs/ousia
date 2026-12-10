# Repository guidance

- Authoritative design lives in `design/src/`, `design/src-tauri/`,
  `design/crates/`, `design/codex/`, and `design/marketing/`.
- Mirror every hand-maintained source file under `src/` and `src-tauri/` at the
  same relative path, replacing its complete source suffix with `.md`.
- Mirror locally maintained `codex/` changes under `design/codex/`. Do not
  document untouched upstream files.
- Mirror maintained crate manifests, READMEs, and Rust source under
  `design/crates/`. Exclude lockfiles, generated output, and third-party
  reference material.
- Mirror maintained marketing HTML, CSS, JavaScript, and deployment text under
  `design/marketing/`. Exclude generated output, captures, binary assets,
  third-party licenses, and fonts.
- `design/research/` holds non-authoritative investigations, parked proposals,
  and operational notes; it is exempt from source mirroring.
- `design/implementation/` holds numbered delivery slices and is exempt from
  source mirroring.
- Each design document briefly states the current what, why, and how.
- Keep design writing brief and direct.
- The user performs visual testing. Do not perform visual testing unless
  explicitly requested.
- Keep source files below 1,000 lines including inline tests; split them by
  responsibility before they exceed that limit.
- Remove superseded or legacy decisions instead of preserving their history.
- Update mirrored design documents in the same slice as structural code changes.
- Before implementation, create the next numbered slice document under
  `design/implementation/` using `NN_meaningful_slice_name.md`; implement only
  after that slice is written.
