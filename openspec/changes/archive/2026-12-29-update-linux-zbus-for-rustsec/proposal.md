# Proposal

## Why

RUSTSEC-2026-0740 affects the shared `zbus` 6.9.0 used by both Linux credential paths. Receiving a malformed D-Bus message can interrupt service or exhaust memory. The repository's advisory scan reproduced the failure on the current lockfile.

## What Changes

Pin the latest patched stable 6.x release, update its required dependency entries and verify both Linux Secret Service clients share that resolution. Keep the existing encryption, timeouts, storage choices and audit policy.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The workspace Rust dependency pin, Cargo lockfile and dependency audit record change. No credential format, API, user configuration or deployment topology changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
