# Proposal

## Why

A pull request can pass its selected tests while dropping Windows x64
platform coverage below main's independent 95% minimum. That happened
after #541, which passed its tests with 10,240 of 10,798 lines covered.

## What Changes

- In `.github/workflows/pull-request.yml`, substitute the existing platform
  coverage task for its selected Windows x64 test task on direct package edits.
- Exercise the batch in `packages/kuru-delivery/tests/repo_validation.rs`
  and explain the exception in `docs/development.md`.

## Impact

The existing worker and required gate propagate failures. The selector,
other hosts, main workflow, thresholds, permissions and credentials stay
unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
