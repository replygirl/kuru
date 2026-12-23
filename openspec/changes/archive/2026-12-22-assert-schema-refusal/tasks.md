# Tasks

## 1. Typed schema condition

- [x] 1.1 In `packages/kuru-memory/src/store.rs`, check the precise project schema refusal for the forged version and run the durable reopen regression.
- [x] 1.2 In `packages/kuru-memory/src/store/open_error_reap_tests.rs`, verify the same error and run the lifecycle lease assertion after the failed active open.

## Evidence

All six targeted real-engine tests passed locally with the prepared supervisor. Both fixtures forge the current project schema plus one and assert the typed project discriminator and both numbers. The active-open test then acquired the lifecycle lease immediately. The durable reopen fixture checked the same condition on validation and reopen. Rust formatting passed. Other operating systems run in CI.
