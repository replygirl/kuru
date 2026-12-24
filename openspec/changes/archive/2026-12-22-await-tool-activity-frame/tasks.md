# Tasks

## 1. Terminal fixture

- [x] 1.1 Make the one-call observation in `apps/kuru-tui/tests/terminal.rs` distinct from the earlier two-call frame.
- [x] 1.2 Exercise the same real PTY transition repeatedly and run format and Cospec checks.

Five consecutive real macOS PTY runs observed two calls, one call, no calls
and the final answer. The existing assertion still rejects any stale activity.
Format and the strict Cospec apply gate passed.
