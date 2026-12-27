# Proposal

## Why

When a helper reads an edited Rust type but shares its name with another
helper, the package walk stops before reaching its tests. A separate match
can then keep the owner from running the affected tests at all.

## What Changes

- Reuse file-local caller tracking in `packages/kuru-delivery/support/pr-impact.awk`
  for helpers in changed source files that reference an edited type or constant.
- Check positive and negative selections through `pr-tests.sh` in
  `packages/kuru-delivery/tests/repo_validation.rs` and document the scope in
  `docs/development.md`.

## Impact

Only the selected PR test filters can expand. The full-owner fallback,
required gate, workflows, permissions and credentials stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
