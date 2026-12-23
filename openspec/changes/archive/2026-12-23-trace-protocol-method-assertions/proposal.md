# Proposal

## Why

A process fixture can assert an entire JSON-RPC request without calling the edited Rust function. Changing the tool request metadata selected only one of two transcript checks before both tests were corrected.

## What Changes

- In `packages/kuru-delivery/support/pr-impact.awk`, connect edited method literals to matching wire assertions in the owner or its direct consumers.
- Test the delivered filters in `packages/kuru-delivery/tests/repo_validation.rs` and document their scope in `docs/development.md`.

## Impact

The existing PR planner and runner can add matches for changed protocol requests. Keep full-package fallbacks, required jobs, hooks, secrets and main coverage unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
