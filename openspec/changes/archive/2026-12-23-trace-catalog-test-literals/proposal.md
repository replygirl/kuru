# Proposal

## Why

A terminal test exercises a built-in command catalog through a compiled process. Its assertions name visible labels, with no Rust call back to the declaration, so a nearby matching unit test can displace the package fallback and leave that interaction untested.

## What Changes

- In `packages/kuru-delivery/support/pr-impact.awk`, link changed data declarations to owner tests that use the same distinctive display or command literals, including previous labels.
- Add positive and negative repository fixtures in `packages/kuru-delivery/tests/repo_validation.rs`, replay actual catalog edits and describe the boundary in `docs/development.md`.

## Impact

This adds matches to the ordinary selective PR runs. Required checks, full verification on main, credentials and platform scheduling stay the same.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
