# Proposal

## Why

The authored-mode undo test on Ubuntu released a fixture before its checked memory owner stopped. That teardown failure can mask an earlier error.

## What Changes

- In `packages/kuru-runtime/src/mode_memory_tests/authored.rs`, keep the fixture and its memory alive through an awaited close on both success and ordinary error paths.
- Exercise the original edit, retirement and undo assertions against managed memory.

## Impact

The existing runtime test keeps its full behavioral coverage and exposes the first failure. No fixture-wide behavior or deadlines change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
