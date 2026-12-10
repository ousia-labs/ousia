# Desktop Release Checklist

## Scope

Release work for Ousia's shared OpenAI backend. Documents and
conversations are stored locally; inference uses the user's ChatGPT account.
macOS distribution has its own [checklist](macos_testflight_release.md).

## Shared release checks

- [ ] Build from a clean checkout with the pinned Codex submodule and locked
  dependencies. Record the source revision and dependency versions.
- [ ] Verify account sign-in, cancellation, refresh, restart and sign-out from
  the signed application on each supported platform.
- [ ] Verify model/reasoning selection, analysis, conversations, reanalysis,
  cancellation and failure recovery with a real account.
- [ ] Confirm credentials use the operating system's credential store and never
  appear in frontend state, exported documents or release diagnostics.
- [ ] Test writing, autosave, reopening, branching, deletion and exports while
  inference is unavailable. Account access must not gate document storage.
- [ ] Confirm privacy, support and review material describes the shipped behavior
  and intended account-access arrangement.
- [ ] Inventory required third-party notices for the actual packaged dependencies.

- [ ] Verify the bundled `codex-code-mode-host` executes a calculation, exits
  after cancellation/shutdown, and retains sandbox inheritance in signed macOS
  builds. Use the upstream-pinned V8 artifact checks in the npm build launcher.

## Windows

- [ ] Choose Microsoft Store/MSIX, Tauri NSIS or both before implementing release
  automation and documenting each channel's data lifecycle.
- [ ] Build the embedded Codex backend and native dependencies for each advertised
  Windows architecture; a successful macOS build is not Windows verification.
- [ ] Test credential storage, browser sign-in/callbacks, editing, analysis,
  conversations, cancellation and exports on clean supported Windows machines.
- [ ] Decide how uninstall handles Ousia data. Keep document deletion and account
  removal explicit; an update must preserve documents, conversations and settings.
- [ ] Test install, update, repair, uninstall and reinstall through the intended
  distribution channel.
- [ ] Sign and inspect the installer and application before release.

## Current evidence

Passing automated checks and a debug macOS bundle do not establish a signed
release or Windows or Linux support. Record verification against the exact
source revision being shipped. Desktop platform checks remain necessary before
advertising those builds.
