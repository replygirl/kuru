# Proposal

## Why

A part can answer a question and ask to settle a disagreement in the same completion. Applying the history filter to that live completion erased both its draft and its answer, even when the part had already supplied a useful reply.

## What Changes

- Use the same private-note decision for a live reply and the request for a replacement answer.
- Keep the conservative rules for stored arguments, accompanying text and private reasoning. Dispatch still checks the original calls.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The actor in `packages/kuru-runtime/src/actor.rs` must honor the existing peer cognition contract and the behavior in the memory guide. No provider protocol or stored format changes.

## Surfaces

- [ ] interactive — terminal interaction
- [ ] deploy — runtime topology
- [ ] integration — external contracts
- [x] agent-behavior — preserving the speaker’s reply
