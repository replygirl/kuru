# Proposal

## Why

A framework currently chooses six Rust policy implementations. An author cannot distinguish a deliberate absence from a missing choice or find every statement refused before a session starts.

## What Changes

- Represent choices, explicit absence and omitted decisions independently and inspect the default used for every omission.
- Resolve built-ins through the same bounded, serializable declarations as authored profiles, retaining their exact identities and behavior.
- Report rule-specific refusals together. Preserve sources, grounds for disputed claims and named departures in human inspection. Surface only default and departure identifiers in active traces.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` gains the authoring, validation and inspection contract.

## Impact

The core owns statement data and profile resolution. The runtime retains authority and emits a bounded notice for defaults or departures. The TUI can render it. This change adds no mode file discovery or provider input.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
