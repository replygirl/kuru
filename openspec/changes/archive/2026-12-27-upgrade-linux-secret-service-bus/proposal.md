# Proposal

## Why

The [advisory job on main](https://github.com/replygirl/kuru/actions/runs/52122602789/job/161170717318) failed on [RUSTSEC-2026-0724](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0724.md). The pinned D-Bus client can stop receiving messages on Linux. Both the credential adapter and Kuru's noninteractive Secret Service operations depend on that client.

## What Changes

Move both paths onto a single patched D-Bus client. Keep the native credential backends and their existing record formats, prompts, encryption, exact-account checks and errors. Keep RustSec scanning mandatory.

## Capabilities

### Modified Capabilities

## Impact

Workspace Cargo pins, lockfile and the credential boundary in `kuru-platform`. No credential migration, installation step, workflow exception, new permission or public API change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — native credential stores and Linux Secret Service
- [ ] agent-behavior
