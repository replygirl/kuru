# Verification

## 1. Proposed merge checks [critical]

- [x] 1.1 @integration (agent) exercise changed-file selection, pre-push and workflow checks -> Real Git tree comparisons selected both packages on a move, the old owner on deletion, every crate on a shared lock, and no crate on a docs edit with a newline. A missing base failed. hk selected two of eight package lints for the logout change. The delivery suite passed 504 tests with two ignored and one stale workflow inventory, then all 29 repository tests passed after registering the new workflow. Actionlint, ShellCheck, format, package Clippy, repository checks and docs passed.
- [~] 1.2 @runtime (agent) run the proposed merge on GitHub Actions ubuntu-latest -> defer: the hosted proposed merge is created after push. Check ci-gate on that SHA. The shared Linux keyring, native main and Windows checks cannot be exercised on this macOS host.
