# Proposal

## Why

A gateway fix selected three new tests while dropping existing checks of the
same store. A receiver method can share a name with both other methods and
free functions, so the ordinary caller walk stops before those checks.

## What Changes

- Widen a nonempty owner selection for direct uses of an edited receiver
  in `packages/kuru-delivery/support/pr-impact.awk`.
- Reproduce the mixed change with an isolated Git repository in
  `packages/kuru-delivery/tests/repo_validation.rs`.
- Explain the scope and limitations in `docs/development.md`.

## Impact

Only PR test names are affected. Preserve full-owner fallback, the main
coverage suite, cross-package selection, workflow permissions and required
checks.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
