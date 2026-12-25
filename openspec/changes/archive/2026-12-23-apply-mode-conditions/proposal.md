# Proposal

## Why

A whole-system condition can change the abilities and workload of every unit without introducing another actor. An authored mode also needs to make the signals, interpretations and pace of those changes explicit and inspectable.

## What Changes

- Add optional bounded condition, frame and activation pace statements. Provide deterministic decisions over recorded inputs and retain the current behavior for undeclared statements.
- Capture a person-supplied modeled signal separately from its estimate and confidence. Let zones reduce participation and remove abilities at both request construction and dispatch. Apply framing alongside original contributions.
- Persist condition changes, offer inspection and declared revisions, and record the effective decisions and paced activation with the turn.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` defines the optional condition, frame and pace statements and named refusals.
- `mode-policy-dispatch` applies the checked snapshot to participation, offers, dispatch and activation.
- `command-registry` exposes inspection and deliberate input and revision.

## Impact

Core declaration and decision types, runtime turn admission, selection and tool dispatch, terminal controls, usage and mode documentation. Optional state uses checked per-mode keys and the session checkpoint. No new provider, system permission, sensor, SQL schema or scheduled work.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior

## Agent behavior

A mode may lower participation, withhold tools and add authored perspective to the current request. No mode gains a tool, permission or access to another participant's history. Existing profiles keep their current requests.
