# Proposal

## Why

The Windows native job on #320 selected 127 connector tests. The resulting command exceeded the shell limit before a test could run. Test count does not bound command length.

## What Changes

- In `packages/kuru-delivery/support/pr-tests.sh`, bound each filtered task by ASCII argument bytes. Preserve the selected names and pass them in order through the ordinary package task.
- Add repository fixtures for long selections, a late failure, fallback and single long names. Document the behavior in `docs/development.md`.

## Impact

Filtered PR tasks can run in batches. Failure propagation, full native checks on main, hooks, build inputs and branch requirements stay intact.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior

## Operational surface

The existing PR job uses the same shell, package tasks and permissions. Small sets need one invocation. Rerun the updated branch after bringing in this change. Reverting it restores the Windows size failure.
