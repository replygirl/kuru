# Tasks

## 1. Check fork editor readiness

- [x] 1.1 Use the exact populated cursor and prompt on the same Windows frame and check the resulting scenario with Windows-target lint.
- [x] 1.2 Check the corresponding real session transition through the local PTY and record remaining native evidence.

## Observations

Windows job 158221495206 captured the correct fork label and heading while the host expected a placeholder cursor. Windows-target Clippy and the real macOS session CLI and PTY passed. Native ConPTY execution follows on the PR.
