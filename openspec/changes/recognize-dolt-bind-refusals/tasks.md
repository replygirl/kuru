# Tasks

## 1. Recognize the refused bind

- [x] 1.1 Hold the selected port with a socket that never listens in `packages/kuru-memory/src/server/startup_budget_tests.rs` and verify the bundled engine's start fails after one attempt.
- [x] 1.2 Recognize the refused bind in `packages/kuru-memory/src/server.rs` and verify the test from 1.1 passes.
- [x] 1.3 Replay the captured line through the controlled child and compare altered lines, and verify only exact reports retry.
- [x] 1.4 Run the package suite with host and Windows lint and verify all pass. The archive commit follows this one.
