# Proposal

## Why

Native recall checks wait for a plural label after one turn, even though the refreshed status correctly says `1 turn`.

## What Changes

- Use the matching singular and plural count labels in `apps/kuru-tui/tests/terminal.rs` and `apps/kuru-tui/tests/support/windows_recall.rs`.

## Impact

Existing PTY and ConPTY tests still wait for a completed frame and the same durable turn counts.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
