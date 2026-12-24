# Proposal

## Why

A person can inspect a canonical relationship but cannot tell when a peer formed it or when someone selected it later. Part histories also mix private work with replies, so a screen needs a projection that identifies what can safely be shown.

## What Changes

- Record each relationship formation and explicit or policy-driven activation with its session, any admitted turn and the proposer. Commit that record alongside the change.
- Expose current active and archived parts, modeled reports, relationship membership and focus from stored runtime state.
- Expose paged read-only relationship activity, private history metadata, provably public text and authorized notes, with a visible gap where no formation record exists.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `peer-cognition` gains a readable, privacy-preserving activity and membership projection.

## Impact

Changes runtime session and membership updates, turn settlement, public read APIs, memory docs and managed tests. Uses existing state keys, read cuts and addressable messages without changing the SQL schema, wire protocol, prompts, routing or candidate ownership. Terminal controls follow separately.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
