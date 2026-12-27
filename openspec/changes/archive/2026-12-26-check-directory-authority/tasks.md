# Tasks

## 1. Filesystem identity

- [x] 1.1 Check recovery keys in `packages/kuru-platform/tests/filesystem.rs` against two retained child handles, including a recorded volume change that only Unix may rebind.
- [x] 1.2 In the same suite verify workspace keys on a fresh open, a replacement under the same name and a source on another volume. Check the focused tests and target-specific lint.

## Observed checks

All 29 filesystem tests passed on macOS Arm64, including retained keys across replacement and the simulated remount. Formatting and all-target Clippy passed on the host and for Windows x64 and Arm64. Native Windows execution and the updated x64 coverage measurement require the hosted runners.
