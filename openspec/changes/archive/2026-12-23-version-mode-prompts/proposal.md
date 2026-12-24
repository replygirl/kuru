# Proposal

## Why

A stored part ID survives an edit to its instructions. Stable IDs keep earlier memory reachable, but an inspector also needs a way to distinguish generations of the mode and Kuru's shared prompts.

## What Changes

- Compute two independent SHA-256 digests covering a resolved mode and the common prompt text. Allow an optional bounded human label beside the mode digest.
- Derive named revisions from behavior fixtures for compiled policies. Bind those revisions to the mode digest.
- Build live prompts and the shared version from the same templates. Preserve provider inputs, seed bytes and the boundary of the reusable prefix.
- Explain the version contract and pin it with mutation and request checks. Persistence, adoption and inspection follow separately.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mode-policy-contract` defines generation identity for a resolved profile and for Kuru's shared prompt text.

## Impact

Touches core declarations and policies, runtime request assembly, documentation and tests. Requires no storage, protocol, configuration or dependency change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
