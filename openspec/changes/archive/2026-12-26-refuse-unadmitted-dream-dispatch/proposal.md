# Proposal

## Why

An earlier change moved dream-step admission ahead of ordinary memory dispatch. If a future caller sends one directly, that dispatcher still panics and can take the memory owner down.

## What Changes

- Reject an unadmitted dream step at the same boundary that rejects an unadmitted backup.
- Run the shipped-code panic checks across all newly joined entry points. Keep any integration-only crate roots explicitly test-only.

## Capabilities

### Modified Capabilities

## Impact

The checked memory dispatcher in `packages/kuru-memory/src/service/rpc.rs` and its contract tests. No change to the wire format, normal admission or candidate promotion.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
