# Proposal

## Why

The native voice tests ask ConPTY for an empty prompt while checking dictated text, an unsent character during playback and a preserved draft after device errors. A correct frame can never satisfy both conditions.

## What Changes

- Use the existing completed draft checks in `apps/kuru-tui/tests/support/voice.rs` for dictation, playback during input and denied or unavailable audio.
- Keep typed and dictated requests, explicit submission, permission, hook and export assertions intact.

## Impact

Only test synchronization changes. The native terminal driver, deadlines, fixture and production inputs are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
