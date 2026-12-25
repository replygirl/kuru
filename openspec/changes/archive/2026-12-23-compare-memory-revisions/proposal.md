# Proposal

## Why

A revision list tells an operator which commits exist, but does not show what changed in each part's memory. Comparing a retained dream to the committed project currently requires access outside Kuru and risks confusing private conversation, system rows or summary material with beliefs.

## What Changes

- Add a bounded operator comparison of two named revisions, including checked retained candidates. Report logical additions, removals and changes grouped by owning identity, with an optional single-owner filter.
- Classify notes separately from conversations, context summaries, membership, relationships and other state. Keep private deliberation, reasoning, bookkeeping and raw state out of the result.
- Provide the same checked read in the CLI without starting a provider or opening a writable store. Origin lookup, selective revert and interactive navigation will follow separately.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `versioned-memory` covers typed, revision-bound comparisons over checked project history.

## Impact

Changes the memory facade, typed private service, Dolt reads, runtime identity selection, CLI, user documentation and native fixtures. Advances the private service minor and its contract pin. No schema migration, new dependency, actor capability or write path.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
