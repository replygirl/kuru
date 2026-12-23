# Proposal

## Why

The native recall test waits for an empty-draft placeholder immediately after selecting the entire draft. Its failure frame shows the selected draft still present, as expected before Backspace.

## What Changes

- In `apps/kuru-tui/tests/support/windows_recall.rs`, check the active selection and native cursor at the start of the intact draft. Wait for the empty composer after deleting it.

## Impact

The existing ConPTY test uses the existing native cursor receipt at both widths. No input or timeout change.
