# Proposal

## Why

People can work in unrelated directories with the same Kuru data directory. Before a mode can use personal memory, Kuru needs a checked, stable identity independent of any repository or login. Replacing a missing identity when records already exist could detach someone from those records.

## What Changes

- Define project and personal scope kinds with separate canonical prefixes and checked digests.
- Restrict personal addresses to their own note and named-store locations. Reject session and private-history grants from a personal scope.
- Resolve one marker under the retained private data directory. Separate inspection from explicit creation, serialize creation and refuse questionable evidence with distinct causes.
- Keep owner admission and actor input unchanged until the next stages.

## Capabilities

### New Capabilities

- `personal-memory` covers the canonical local identity and personal namespace boundary.

### Modified Capabilities

## Impact

`kuru-core` owns scope parsing and namespace construction. `kuru-memory` owns the private marker lifetime and error classification. Architecture and memory docs describe the storage boundary and recovery unit. No new service operation, schema, prompt or CLI.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — private files, identity and existing namespace policy
- [ ] agent-behavior
