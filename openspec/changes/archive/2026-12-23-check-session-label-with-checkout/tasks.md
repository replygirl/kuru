# Tasks

## 1. Check session labels and locations together

- [x] 1.1 Confirm the three complete expected sequences in `apps/kuru-tui/src/ui.rs` and verify the filtered selection.
- [x] 1.2 Run the session picker group and formatting checks.

## Local evidence

The integrated app run exposed a stale expected label order. The assertions in this branch's `ui.rs` already held the complete sequences (#394), so no source change was needed here. All three local session picker tests and formatting passed. The active, moved and unavailable rows show their own checkout names. Filtering the escaped name still selects the exact session.
