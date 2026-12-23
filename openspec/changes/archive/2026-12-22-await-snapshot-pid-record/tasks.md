# Tasks

## 1. Snapshot reader cleanup fixture

- [x] 1.1 Observe a complete PID before injecting either reader-start failure and verify that neither path leaves an unreaped child.
- [x] 1.2 Repeat the targeted test and run the platform package checks.

## Evidence

The unmodified fixture failed with an unpublished helper PID on macOS. After synchronizing with the full record, all 151 platform tests passed and the exact partial-reader-start test passed eight further runs. Host and Windows-target platform Clippy passed.
