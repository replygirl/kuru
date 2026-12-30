# Tasks

## 1. Completed welcome on native Windows

- [x] 1.1 In apps/kuru-tui/tests/windows_terminal.rs, check the persisted conversation, mode and composer together. Both ConPTY failure traces showed the expected title and prompt. The next assertion still checks for 450 ms of quiet.
- [x] 1.2 Check the PR selection and local formatting. The test appears in this PR's 416 local matches and Rust formatting passed. Replaying the original welcome diff still misses a label in a function body, which needs a selector follow-up. Windows CI supplies native execution. The archive commit follows this one.
