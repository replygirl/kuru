# Proposal

## Why

A shared edit can reach several hundred tests in each of multiple crates. The current round-robin planner places up to four of those selections on one native runner, even though the previous Windows invocation of the memory selection alone took almost half the job budget.

## What Changes

- Use the work already identified by `packages/kuru-delivery/support/pr-checks.sh` to give large selections separate workers. Retain compact groups for small owners and preserve the filtered runner and full fallbacks.
- Check the actual emitted job matrix, thresholds and exact owner coverage in `packages/kuru-delivery/tests/repo_validation.rs` and explain scheduling in `docs/development.md`.

## Impact

Native PR workers may increase for large cross-package edits. Host selection, scope, job timeout, permissions, secrets, caches, the required gate and main coverage are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
