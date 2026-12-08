# Proposal

## Why

Native code signing, notarization and Homebrew distribution shipped with
[v0.12.0](https://github.com/replygirl/kuru/actions/runs/47936990117), but three
documentation sentences still describe them as deferred. Correct them so the
published guidance matches the Release workflow.

## What Changes

- `docs/verification.md`: replace the "native code signing remains deferred"
  statement after the v0.3.2 record with the actual scope. Older records predate
  signing; current releases sign and notarize the macOS executable and
  Authenticode-sign both Windows executables; staged acceptance verifies the exact
  publisher signature and accepts a native Homebrew install and upgrade. Link to
  the signing and Homebrew sections of `docs/release.md`.
- `docs/install.md`: remove "Homebrew distribution itself remains deferred." from
  the Updating section and point to its "Install with Homebrew" section.
- `apps/kuru-docs/guide/installation.md`: make the same correction, pointing to
  that page's own "Install with Homebrew" section.

## Impact

Readers of the verification record, the installation guide and the published
documentation site. No code, workflow, test, dependency or release-process
behavior changes, and `docs/release.md` is unchanged.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [ ] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [ ] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
