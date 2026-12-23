# Proposal

## Why

The linked-worktree change exercised the terminal tests because the test files also changed. Replaying just the picker fix selected the unit checks but missed both native tests that assert the rendered status.

## What Changes

- Connect string-valued Rust match arms in edited functions to tests asserting those labels in `packages/kuru-delivery/support/pr-impact.awk`.
- Exercise edited and unchanged labels, negative matches and fallback with the Git fixture in `packages/kuru-delivery/tests/repo_validation.rs`. Describe the limits in `docs/development.md`.

## Impact

This can widen a local test filter within an affected package. Workflow jobs, secrets, the full-owner fallback and the main suite stay unchanged.

## Surfaces

None.
