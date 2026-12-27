# Proposal

## Why

The retired installer cleanup change edits a Rust module owned by delivery and imported into an app test with `#[path]`. The selector sees a new app test but misses the unchanged installer test in the same executable.

## What Changes

- Follow explicit Rust test module paths across workspace package boundaries in `packages/kuru-delivery/support/pr-impact.sh`.
- Exercise selection and its no-match boundary with `packages/kuru-delivery/tests/repo_validation.rs` and describe it in `docs/development.md`.

## Impact

Only add test consumers in the affected external integration targets. Preserve fallback behavior, checked Git trees, runner and job definitions, credentials, and the full main coverage gate.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
