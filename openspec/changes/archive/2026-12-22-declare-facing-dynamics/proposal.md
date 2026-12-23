# Proposal

## Why

A single ranking policy cannot express a steady speaker or a designated outward voice. A mode also needs to declare who can speak and distinguish failed required contributions from work the flow never requested.

## What Changes

- Resolve facing dynamics, speaker eligibility and work choices from independent statements and validate the roster before activation.
- Keep the runtime responsible for actual availability, requested drafts, activation, target, focus, permissions and hook stops.
- Add public selection evidence to the existing event, headless status and completed terminal record. Preserve legacy replay and withhold private material.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` — speaker eligibility, continuity, designation, required drafts and checked fallbacks.
- `headless-run-stream` — bounded public selection identifiers in JSONL v1.

## Impact

Core policies, runtime dispatch and journal projection, terminal activity and headless delivery, contract tests and mode guidance. No new built-in identity, provider, model or durable schema.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior

## Integration contract

JSONL v1 gains an optional selection object. The three-field event envelope keeps old string and measured details readable. Only validated public identifiers enter JSONL.

## Behavior delta

A previous speaker can continue within a declared current score margin. A designated role or identity may speak without a requested draft. Only an explicit checked replacement can take over after a failure. Work, controls, memory and tools retain their own enforcement.
