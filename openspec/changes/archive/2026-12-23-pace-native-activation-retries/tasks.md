# Tasks

## 1. Windows activation recovery

- [x] 1.1 Adjust the release point in `packages/kuru-memory/src/provision/native_tests.rs` and verify the clock resumes once, after a checked refusal and before retry.
- [x] 1.2 Run formatting, Windows-target lint and relevant host tests and identify the native Windows checks still needed.

## Local evidence

Review confirmed that the only transition back to real time follows the
first observed, checked no-move result, lock contention and release of the
held descendant. Subsequent callbacks leave time running. Production code
and the persistent-blocker test are unchanged. Windows-target Clippy,
workspace formatting and five host activation tests passed. The native
Windows success and persistent-refusal fixtures require the hosted Windows
runner. The previous Windows run failed the success fixture after 95 retries.
