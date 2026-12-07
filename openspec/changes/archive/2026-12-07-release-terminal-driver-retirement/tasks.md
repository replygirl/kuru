# Tasks

## 1. Observe synthetic driver retirement

- [x] 1.1 Update `apps/kuru-tui/tests/terminal.rs` to wait only for the exact synthetic claim's EOF retirement while preserving the original two proofs; verify unexpected inventories fail immediately.
- [x] 1.2 Run the focused real PTY fixture and Rust formatting check; record observed results and archive the change.

## Observed evidence

- Local macOS: `mise run //apps/kuru-tui:test -- --test terminal two_fresh_terminals_share_owner_and_keep_private_sessions_through_eof -- --exact --nocapture` passed the real PTY fixture (1 passed, 0 failed; 7.45 seconds). Other package tests were filtered out.
- `mise run format:rust` and `git diff --check` passed.
- Code review confirms each observed inventory must retain both original full proofs; only their exact two claims or those claims plus the exact synthetic proof are accepted during retirement. Other inventories fail immediately.
- Ubuntu native rerun and the full suite were not run locally; native CI must provide that evidence. The original Ubuntu release failure reported three claims against the immediate two-claim assertion.
