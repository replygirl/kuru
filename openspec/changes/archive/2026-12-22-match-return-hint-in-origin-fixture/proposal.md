# Proposal

## Why

The sender-origin PTY regression joined the toolbar change with the previous return-key spelling. Ubuntu captured a completed prompt but waited the full bound for obsolete text.

## What Changes

- In `apps/kuru-tui/tests/terminal.rs`, match the return glyph alongside both role labels and the original prompt.

## Impact

Only this existing terminal assertion changes. The frame wait, labels and time bound stay intact.
