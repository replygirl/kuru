# Proposal

## Why

A previous report in project topology can currently win a conversation in another session. The selector also treats an absent report as a reported zero, obscuring which participants activated this turn.

## What Changes

- Give the validated mode an explicit activation source, fading rule, direction precedence, fallback and speaker handoff choice.
- Establish evidence during a turn, publish it with each speaker decision and keep prior influence local to the completed session.
- Exercise the original four modes and scripted changes of speaker under shared runtime authority.

## Capabilities

### New Capabilities

### Modified Capabilities

- `peer-cognition` governs current activation, prior influence and passing.
- `mode-policy-dispatch` validates each choice against the selected mode.
- `typed-runtime-events` carries numeric evidence in the existing selection detail.

## Impact

Core policy, runtime turn state, session representation, event projection, behavior fixtures and framework documentation. Optional state reads older sessions with no prior evidence. No new service, provider or engine dependency.

## Surfaces

- [x] interactive — the selection trace
- [ ] deploy — unchanged topology
- [ ] integration — no external service changes
- [x] agent-behavior — the next speaking request
