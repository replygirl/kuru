# Keep unit tests that call a sibling module explicitly

## Why

In the permission review diff the selector skipped a loopback HTTP test that calls `holdout::cases()`. Several modules define `cases`, so the unqualified trace stopped even though the test named the edited module.

## What Changes

- Extend `packages/kuru-delivery/support/pr-impact.awk` to use explicit sibling module paths for ambiguous top-level calls.
- Exercise same-name functions in the repository planning fixtures and document the selector in `docs/development.md`.

## Impact

Widen an existing package test filter only. Preserve empty-selection fallback, other module boundaries, the CI matrix, workflow authority, credentials and full checks on main.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
