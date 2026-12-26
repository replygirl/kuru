# Tasks

## 1. Recognize a departed server

- [x] 1.1 Stop a real engine at both points of the check in `packages/kuru-memory/src/server` tests and verify the CI error appears.
- [x] 1.2 Ask the published port again after a lost connection in `packages/kuru-memory/src/server.rs` and verify the tests from 1.1 pass.
- [x] 1.3 Verify that a silent listener and every answered refusal stay terminal.
- [x] 1.4 Run the related tests with host and Windows lint and verify all pass. The archive commit follows this one.
