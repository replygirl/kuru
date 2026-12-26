# Tasks

## 1. Verify Slack's upgrade ticket

Six isolated Slack tests passed on macOS. The locked all-features, all-targets gateway Clippy check with warnings denied no longer reports `result_large_err`. Package formatting and the repository metadata check passed.

- [x] 1.1 Move the header assertions in `packages/kuru-gateway/src/slack/tests.rs` to the defined callback and verify Slack's isolated socket tests, package formatting and warnings-as-errors across all gateway targets. The archive commit follows this one
