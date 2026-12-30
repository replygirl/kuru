# Proposal

## Why

A test that drives a compiled program can check a label without calling the function that emits it. Replaying the revised Windows welcome assertion against the original change missed the test because the heading was a string in a function body.

## What Changes

- In `packages/kuru-delivery/support/pr-impact.awk`, match exact multiword labels on edited lines of Rust functions with their test readers.
- Cover old and new text, unrelated neighbors and the full-suite fallback in `packages/kuru-delivery/tests/repo_validation.rs`. Document the limits in `docs/development.md`.

## Impact

Only nonempty local PR filters can widen. Jobs, permissions, secrets, full-suite fallbacks and gates stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
