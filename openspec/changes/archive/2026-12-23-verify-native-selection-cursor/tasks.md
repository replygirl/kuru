# Tasks

## 1. Bind assertions to the visible draft

- [x] 1.1 In `tests/support/windows_recall.rs`, verify selection state, full text and the native start column before Backspace, then verify the empty placeholder.
- [x] 1.2 Run editor regressions, formatting and Windows-target lint. Record native execution separately.

## Local evidence

The failing native frame showed both the selection and the complete text. The corrected check also queries the real console cursor at the start of that text. Fifteen host editing cases passed, including PTY recall at 80 and 120 columns, along with formatting and Windows-target Clippy. The Windows runner will exercise the native cursor receipt.
