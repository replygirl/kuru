# Verification

## 1. Source commands and advisory fetch [critical]

- [x] 1.1 @regression (agent) exercise a loopback response with delayed chunks across the old total and one with a stalled body -> The loopback trickle case first returned Offline under the total request limit. With a read silence limit it and the stalled-body case passed in all six notice tests.
- [x] 1.2 @integration (agent) run an owned source command through progress, quiet output and cancellation -> The native macOS source fixtures drained output beyond the saved prefix across the former deadline, stopped silent output and cleaned up cancellation. The source and command run also passed the bootstrap case.
- [~] 1.3 @e2e (agent) drive a source update with the native Windows CLI and selected build fixture -> defer: Windows target Clippy passed for delivery and the application. An actual owned Windows job requires native CI. The local host runs macOS.

## 2. Compatibility

- [x] 2.1 @equivalence (agent) run targeted lints, release notice and source regressions and check documentation -> Targeted delivery and application checks, host and Windows Clippy, format, tooling and documentation passed. A final delivery lint on both targets and formatting check also passed with bounded diagnostic samples.
