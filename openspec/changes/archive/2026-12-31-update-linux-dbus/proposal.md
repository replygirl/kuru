# Proposal

## Why

The mandatory advisory scan on main reports [RUSTSEC-2026-0752](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0752.md) on the pinned zbus 6.11.0. The advisory concerns D-Bus service availability. Kuru uses the library for Linux Secret Service client access.

## What Changes

Update the exact D-Bus dependency to the patched 6.12.0 and resolve its matching macro crate. Preserve the existing Secret Service adapter and advisory policy.

## Capabilities

### Modified Capabilities

## Impact

The workspace Cargo pin and Cargo.lock change. No application code, store format or user configuration changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Linux Secret Service client library
- [ ] agent-behavior
