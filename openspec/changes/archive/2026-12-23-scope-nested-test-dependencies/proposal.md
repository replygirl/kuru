# Proposal

## Why

A private function inside a test can be called only in its enclosing scope. A change reaching one nested query helper in memory tests reached 192 direct callers of unrelated query functions, including SQL calls. The dependency walk also risks losing a real caller by counting a nested function as another declaration of the same name.

## What Changes

- Follow the body of nested Rust helpers in the enclosing function in `packages/kuru-delivery/support/pr-impact.awk`.
- Check nested edits, transitive callers and same-named unrelated methods in the Git fixtures. Document the boundary in `docs/development.md`.

## Impact

Affects pull request filters, preserving broad owner fallbacks and all full runs on main. No new tasks, package pins, platform exclusions or scheduling rules.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
