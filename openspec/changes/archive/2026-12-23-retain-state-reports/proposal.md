# Proposal

## Why

Kuru keeps the latest modeled state of each part and relationship. A person reviewing how those states changed has no ordered record to inspect, and a mode cannot explicitly take a recent sequence into account.

## What Changes

- Retain each new modeled state with its identity, session, turn or operation and recording time in the same committed write as the current state.
- Offer private, bounded timeline pages in the existing parts and relationships inspector and the memory CLI. Forget an exact selected report with a receipt and keep the projected current state coherent.
- Give modes independent choices for reading one's own recent reports and using recent evidence in speaker selection. Keep the four built-in modes on their existing inputs and selection rules.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `versioned-memory` — ordered project records and version-preserving removal of one report.
- `peer-cognition` — private historical visibility and optional selection using completed evidence.
- `command-registry` — bounded timeline inspection and explicit removal through the existing memory commands.

## Impact

The shared mode contract, checked memory facade and private mutation protocol, runtime state and selection, terminal inspection, command line, tests and docs change. Existing message and state tables carry new records without a SQL migration. Legacy current reports stay readable. No missing history is reconstructed.

## Surfaces

- [x] interactive — parts and relationships inspector, provider-free memory commands
- [ ] deploy
- [x] integration — existing managed Dolt owner and private protocol
- [x] agent-behavior — private context grant and explicitly declared activation rule
