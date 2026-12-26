# Proposal

## Why

Configuration projection and the policy constructors rely on values that were already checked. Some paths discard that proof before recovering the value through an unchecked accessor. This makes the distinction between internal constants and outside input harder to review.

## What Changes

- Carry validated values through configuration claims, model enrichment, and policy construction.
- Keep an explicit local reason at any remaining assertion about a fixed internal value.
- Account for externally supplied offsets and indices in the core audit.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only `packages/kuru-core` and its tests are in scope. Configuration provenance, schemas, validation boundaries, catalog values, exact prompt and mode behavior, and registered version digests must remain unchanged. No migration, protocol revision or dependency is needed.

## Surfaces

- [ ] interactive — unchanged commands and presentation
- [ ] deploy — no workflow change
- [ ] integration — no protocol or dependency change
- [x] agent-behavior — preserve exact mode and model behavior
