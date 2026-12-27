# Proposal

## Why

The composed storage and Dialogical lifecycle fixtures exhausted the default Windows x64 test stack. Both combine several launches, turns and reopen checks in a single large async function.

## What Changes

- Split the storage phases in `packages/kuru-runtime/src/mode_memory_tests/authored/composition.rs` so setup, reviews and undo can release their temporary state separately.
- Split the mode changes, coalition, grounded position and reopening in `packages/kuru-runtime/src/tests/builtins/new_modes.rs` without changing the conversation sequence.

## Impact

The two tests keep their assertions and cleanup. Production behavior, test inventory and stack limits stay unchanged.
