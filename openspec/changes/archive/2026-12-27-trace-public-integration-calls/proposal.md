# Proposal

## Why

The #537 terminal change selected 88 filters and missed the visual tests. The same name is used for several draw functions and for unrelated render helpers.

## What Changes

- Follow calls to affected public functions through local integration helpers in `packages/kuru-delivery/support/pr-impact.awk`.
- Exercise the caller and an unrelated namesake in `packages/kuru-delivery/tests/repo_validation.rs`. Describe the boundary in `docs/development.md`.

## Impact

Only the list of tests in the existing PR jobs changes. Keep the full package fallback, required jobs, permissions, secrets and coverage threshold intact.

## Surfaces

- [ ] interactive
- [x] deploy — pull request test selection
- [ ] integration
- [ ] agent-behavior
