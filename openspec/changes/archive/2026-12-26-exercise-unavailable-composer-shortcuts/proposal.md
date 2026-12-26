# Proposal

## Why

Alt+V starts dictation by default. The unavailable-action test tries to bind it to the parts picker too, so conflict detection stops the test before it exercises the draft.

## What Changes

- Give the parts picker its own unused Alt shortcut in `apps/kuru-tui/src/ui/bindings/tests.rs` and exercise the dictation conflict in the rejection cases.

## Impact

The existing composer tests cover both conflict detection and draft preservation with no additional processes. The shipped shortcuts stay the same.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
