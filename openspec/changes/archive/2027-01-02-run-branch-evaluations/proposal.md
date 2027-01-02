# Proposal

## Why

Requiring main for manual evaluation forced maintainers to merge temporary test inputs before assessing their value. Both evaluation workflows should run on a selected branch as soon as it is pushed.

## What Changes

- Accept repository branches in the permission and harness Actions jobs and enforce the same dispatch conditions in their Rust entry points.
- Keep the manual trigger, exact checkout, dedicated secrets, spend checks and first-attempt restriction.
- Document direct branch experiments and align the three project command policies for the two evaluation workflows.

## Impact

Maintainers can test a pushed revision without opening a PR. The workflows use the chosen revision's code and existing paid service keys. Application behavior, release jobs and publishing permissions stay unchanged.

## Surfaces

- [ ] interactive — no application interface changes
- [x] deploy — manual Actions job conditions
- [x] integration — GitHub dispatch context and project command grants
- [ ] agent-behavior — no changes to inference or agent decisions
