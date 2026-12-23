# Proposal

## Why

A command already waits while its own project memory service advances. An
individual Dolt engine start still expires after one total interval, even
when the supervisor has secured its lease, proved the data directory and
completed several bootstrap operations. The command cannot see that work.

## What Changes

- Carry completed startup steps on the existing private lifetime channel
  when the client requests them. Only a final authenticated result permits
  access. Keep legacy requests single-response.
- Bound Dolt admission, bootstrap, the initial authenticated probe and
  opening pools by observable progress. Preserve stalled-start diagnostics,
  authenticated ownership, limited port-collision recovery and cleanup.
- Document the startup setting and cover progressing and stalled lifetimes
  with controlled clocks and real engine fixtures.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-owner` includes verified engine startup work in readiness progress.
- `versioned-memory` observes checked startup phases through initial pool verification.

## Impact

Changes the internal supervisor exchange and opening path in
`packages/kuru-memory/src/server.rs`, tests and configuration docs. No new
configuration, schema revision, public RPC, address, credential or dependency.

## Surfaces

- [x] interactive — how long the existing readiness indicator waits and why it fails
- [x] deploy — lifetime channel between the memory opener and its native supervisor
- [x] integration — Dolt bootstrap, identity and SQLx connection acquisition
- [ ] agent-behavior — no prompt or model changes
