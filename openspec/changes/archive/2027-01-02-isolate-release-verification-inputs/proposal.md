# Proposal

## Why

The upgraded mise, HTTP client and archive stack meet in the published installer verifier. Testing the entire decision currently requires a real public release, so the first post-upgrade coverage merge left the handoff from release selection through verified installation unexercised.

## What Changes

- Separate the production constructors from private release verification in `kuru-delivery/src/published.rs` and `published_windows.rs`.
- Drive the same decisions with a loopback release server and synthetic Windows installation outputs under unit tests. Exercise incomplete and contradictory evidence as well as a complete receipt.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The public Rust and command interfaces, release inventories, fixed HTTPS origins, credential scoping, native Windows requirement, command ownership, verification order and receipt format remain unchanged. No operator-supplied endpoints or fixture controls, workflow changes, releases, new dependencies or permission changes.

## Surfaces

- [ ] interactive — CLI UX
- [ ] deploy — publication topology
- [x] integration — GitHub releases and native mise verification
- [ ] agent-behavior — model routing
