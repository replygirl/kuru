# Proposal

## Why

A revised mode file can remove a signal or frame saved under the same mode identity. Inspection, turn admission and ordinary updates may all fail because the saved inputs have no way back to the current defaults. The condition revision also pins only pacing, leaving changes to quantity evaluation and zone limits undetected.

## What Changes

Allow an explicit idle `/condition reset` in the current scope. Validate the stored shape and revision before replacing recognized inputs with the current defaults. Keep incompatible reads explicit, preserve held levels until a fresh release signal and reject uncertain records. Pin the compiled level and zone decisions alongside pace.

## Capabilities

### Modified Capabilities

- `command-registry` — explicit recovery for stale modeled inputs.

## Impact

Touches Kuru's terminal condition command, runtime condition state, core policy revision test and pin, fixtures and user guides. The new condition pin changes the current profile digest. Stored observations and the storage format stay intact.

## Surfaces

- [x] interactive — idle control and visible recovery advice
- [ ] deploy — no deployment change
- [ ] integration — no external protocol change
- [x] agent-behavior — restores declared inputs for future turns
