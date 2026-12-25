# Proposal

## Why

A mode can rank speaking identities, but it cannot say which internal
matter comes first. A longer sequence of internal work also needs a
durable cursor that follows the mode across sessions while leaving a
person's guided exercises under their own control.

## What Changes

- Declare a fixed order or an order by unmet need among named matters.
  Each belongs to an eligible peer. Resolve priority inside the existing
  speaking decision without adding model calls or routing authority.
- Allow a mode to sequence its own matters with the checked step,
  condition, return and turn bounds already used for exercises.
- Advance a shared step with the completed turn. Show the current
  procedure and a way to stop it while idle or during work.
- Retain public evidence of the decision and progress on exact retry.
  Preserve ordinary modes, requested targets, private boundaries and
  explicit personal exercise consent.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` — independent order and procedure declarations.
- `mode-policy-dispatch` — deterministic choice and shared progression.
- `conversation-profiles` — status, exit and personal exercise separation.

## Impact

The change affects mode resolution in `kuru-core`, speaking choices,
checkpoint metadata and human events in `kuru-runtime`, and the command
registry, active indicator and cancellation in `kuru`. Use the existing
project state and transcript checkpoint operations. No wire change,
migration, external tool or dependency is required. Developmental effects
on future dreams will be a separate change.

## Surfaces

- [x] interactive — procedure indicator, status, stop and activity
- [ ] deploy — no deployment change
- [ ] integration — no external contract change
- [x] agent-behavior — matter selection and the selected peer's request
