# macOS TestFlight Release Checklist

## Scope and current evidence

Release checklist for the OpenAI-only desktop build. The shared Codex app-server is
compiled into Ousia. The application does not require an installed Codex CLI or
Node runtime.

Automated checks and debug bundles do not establish TestFlight readiness.
Prior uploaded artifacts are not evidence for a new source revision. Release
artifacts and their verification records are the source of build-specific
delivery status.

## Configuration

The [build script](../../scripts/appstore-build.mjs) currently specifies:

- Product name `Ousia`, bundle ID `com.ousialabs.ousia`, macOS minimum 13.3.
- ARM64, Intel and universal assembly targets, with matching architecture inputs.
- Profile/identity validation, architecture and load-path inspection, nested-library
  signing before application signing, and final signature checks.
- App Sandbox, outbound networking, inbound networking for browser OAuth callbacks,
  user-selected file access and profile-derived Keychain access.
- Explicit external inputs for signing credentials and encryption determination.
- A private Codex data directory, isolated from the user's normal Codex installation.

## Build and signing

- [ ] Confirm all advertised deployment targets against the current dependency graph.
- [ ] Install the required Rust targets and build each advertised Mac architecture.
- [ ] Build from a clean checkout with the pinned Codex revision and lockfile.
- [ ] Revalidate certificate/profile identity, team, bundle ID, expiry and intended
  distribution type; keep signing material outside the repository.
- [ ] Inspect architecture slices, deployment versions and load paths for every
  packaged native file. Reject unexpected helper executables.
- [ ] Verify the gradient-ring icons and displayed application name manually.
- [ ] Sign the application and installer, then verify signatures and entitlements.
- [ ] Record revision, build number, dependency versions and checksums with the artifact.

## Sandbox and account lifecycle

- [ ] Confirm documents, SQLite, settings and private Codex state stay in Ousia's
  application container. Do not read the user's separate Codex account or history.
- [ ] Verify release credentials use Keychain with no fallback to plaintext on error.
- [ ] Exercise browser sign-in, cancellation, callback-port conflicts, token refresh,
  restart, sign-out and revoked credentials from the signed app.
- [ ] Verify clipboard use, save dialogs and PDF/DOCX/Markdown exports.
- [ ] Inspect startup, interruption and shutdown; no installed CLI or external daemon
  should be required.

## Inference and document behavior

- [ ] Verify the configured model and reasoning depth are used for every operation.
- [ ] Exercise analysis, feedback and Guided conversations, including cancellation,
  failures and edits made during analysis.
- [ ] Confirm one conversation cycle per analysis, with dialogue shared across modes
  and markers. Reanalysis must start fresh grounding.
- [ ] Exercise restart, resume, compaction, missing-thread recovery and deletion.
- [ ] Inspect actual requests to confirm the intended tool restrictions remain effective.
- [ ] Test offline startup, writing, autosave and reopening independently of account access.
- [ ] Run the final signed build natively on each advertised Mac architecture.

## Privacy and review material

- [ ] Confirm the intended third-party distribution and account-access arrangement
  against current OpenAI documentation and any applicable written agreement.
- [ ] Provide App Review a suitable way to exercise analysis.
- [ ] Publish the matching support and privacy pages for the release.
- [ ] Audit diagnostics, telemetry, thread retention and credentials against actual
  behavior before completing privacy disclosures and review notes.
- [ ] Obtain the appropriate encryption determination and include the required notices.
- [ ] Prepare age rating, screenshots, beta description, feedback email, known issues
  and test instructions for the current build.

## Upload and testing

- [ ] Increment the build number and use the required distribution signing inputs.
- [ ] Validate and upload the signed package through the intended Apple workflow.
- [ ] Confirm processing succeeds before assigning the build to tester groups.
- [ ] Install the processed build on a clean Mac and complete user-led testing.
- [ ] Submit for external testing with an account that has the necessary permissions.
- [ ] Record upload, review and group-assignment results beside the artifact.

## Release gate

A release requires a signed, validated build, account and document verification in
the sandbox, clean-machine testing for every advertised architecture, and matching
privacy/review material. Unit tests and a debug bundle alone do not satisfy this gate.
