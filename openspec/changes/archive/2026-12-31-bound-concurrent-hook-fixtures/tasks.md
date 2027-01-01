# Tasks

## 1. Native annotation fixtures

- [x] 1.1 Bound the Windows command in the two ordering and reconciliation tests in `packages/kuru-runtime/src/hook_tests.rs`. Verify ordering and exactly-once effects with the original tests and Windows-target lint.
- [x] 1.2 Surface the recorded hook outcome on failure and verify the original assertions still detect a deliberately withheld annotation during a local regression run.
