# Proposal

## Why

The terminal fixture can read the completed two-call frame again before the first settlement redraw. Linux coverage observed that race in job 158070104477.

## What Changes

- In `apps/kuru-tui/tests/terminal.rs`, require the visible change from two active calls to one as well as the completed composer trailer before asserting which call remains.

## Impact

Only the existing Unix PTY test changes. No product behavior, sleep or CI budget changes.
