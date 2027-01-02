# Keep crate-visible test helpers out of downstream builds

## Why

[PR 613](https://github.com/replygirl/kuru/pull/613) only changes a test evaluator but its private helpers matched unrelated symbols in the app and runtime. The workspace trace recognizes a bare test module and misses the same declaration with crate visibility.

## What Changes

- Extend the test-only declaration check in `packages/kuru-delivery/support/pr-impact.awk` to an exact `pub(crate) mod child;` after `#[cfg(test)]`.
- Exercise collisions and ambiguous declarations in `packages/kuru-delivery/tests/repo_validation.rs` and document the scope in `docs/development.md`.

## Impact

Narrow the cross-package symbol trace only for stable, test-only subtrees. Keep local tests, source readers, wire matches, broad fallback, platform rules and full main checks. No changes to secrets, required checks, applications or release jobs.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
