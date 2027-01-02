# Proposal

## Why

Rust and several direct dependencies have new stable releases, including major updates to the completion and tokenizer libraries. Bring the shared graph and compiler forward together while preserving Kuru's runtime and release contracts.

## What Changes

- Refresh the root Cargo.toml, Cargo.lock, rust-toolchain.toml, mise.toml and mise.lock. Keep exact workspace pins and review feature selections in the consuming app and package manifests.
- Align packages/kuru-platform/mise.toml and CI toolchain installation with the compiler, including Windows checks.
- Verify consumers against the new crate APIs, reconcile archive writer inputs with the reproducibility workflow, and update the dependency audit and notices.

## Impact

The workspace, native test and release builds, coverage and developer checks will use the same compiler and crate graph. No change to provider routes, tool authority, native API safety boundaries or release permissions is intended.

## Surfaces

- [ ] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [x] deploy — pinned toolchains and the archive writer in CI
- [x] integration — upstream Rust crate contracts across platforms
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
