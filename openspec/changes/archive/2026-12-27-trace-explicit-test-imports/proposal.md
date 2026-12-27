# Proposal

## Why

An edited integration helper can share its name with unrelated functions.
The package trace stops at that name even when an unchanged test file
explicitly imports the edited helper.

## What Changes

- Let `packages/kuru-delivery/support/pr-impact.awk` follow a simple
  explicit import of an edited free function from a uniquely named test
  module through the importing file's existing caller trace.
- Exercise the selection boundary in `packages/kuru-delivery/tests/repo_validation.rs`
  and describe it in `docs/development.md`.

## Impact

Only nonempty PR package filters can expand. Workflow jobs, full-package
fallbacks, gates, secrets and permissions stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
