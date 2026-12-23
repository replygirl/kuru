# Tasks

## 1. Synchronize the account fixture with the displayed turn

- [x] 1.1 Assert the visible busy state and submitted prompt in `tests/support/accounts.rs` before checking dispatch.
- [x] 1.2 Run the real loopback account PTY, formatting and Windows-target lint.

## Local evidence

The macOS loopback PTY completed the busy status, relogin and changed-account queue assertions after observing the busy controls and submitted prompt. Windows-target Clippy and formatting passed. Native Windows execution remains with the PR runner. No live credentials were used.
