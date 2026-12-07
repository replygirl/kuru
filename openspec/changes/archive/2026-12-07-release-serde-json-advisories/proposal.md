# Proposal

## Why

Release run 47831881364 found RUSTSEC-2026-0649 and RUSTSEC-2026-0650 in serde_json 1.0.151. Both advisories identify 1.0.157 as the patched release.

## What Changes

- Pin serde_json 1.0.157 in Cargo.toml, regenerate its Cargo.lock entry and update the dependency inventory in docs/dependencies.md.

## Impact

Workspace builds and release validation use the patched JSON parser.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
