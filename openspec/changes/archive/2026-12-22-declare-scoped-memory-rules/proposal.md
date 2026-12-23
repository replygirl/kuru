# Proposal

## Why

Scoped memory and visibility exist in policy implementations. A portable declaration needs to preserve the same grants, consolidation plan and development rules, including refusals.

## What Changes

- Resolve shared stores, withdrawal rules, consolidation and development through the statement reader.
- Reject plans inconsistent with an explicit proposal ceiling and report every independent rule family that failed.

## Capabilities

### New Capabilities

### Modified Capabilities

- `mode-policy-contract` — expose scoped memory and visibility in declaration preflight.

## Impact

Core reader, real runtime fixtures and mode author guidance. Existing storage, protocol and permission boundaries stay intact.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior

## Behavior delta

A profile can restrict request sources or select a dream plan in data. The same grants and runtime checks apply. Existing built-ins keep their complete defaults.
