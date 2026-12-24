# Proposal

## Why

On PR #334 the Windows runner reached its one-hour limit after seven full package suites. The real memory tests alone took 24 minutes. A shared input still needs all of those suites.

## What Changes

- Partition broad selections across independent native workers, with the same tasks and the same base and head.
- Run static work once and require every worker to succeed. Keep small selections together.

## Impact

The delivery package owns the PR plan, its behavioral fixtures and workflow checks. Only the pull request workflow consumes this plan. Document the scheduling rule in the development guide. Keep main, releases, path and symbol selection, credentials and timeouts unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
