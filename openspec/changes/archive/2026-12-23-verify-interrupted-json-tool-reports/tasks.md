# Tasks

## 1. Exercise the headless run contract

- [x] 1.1 Check the exact public file-write receipt on failed JSON delivery in `apps/kuru-tui/tests/support/headless.rs` and verify the file effect.
- [x] 1.2 Assert cancellation metadata for the Windows interrupt and empty capture on broken stdout, retaining exact retry checks.
- [x] 1.3 Run the host fixture, Windows lint and format checks. Record the platform boundary for native verification.

## Local evidence

Four macOS headless subprocess cases passed against the local HTTP provider. The failed JSON case found exactly one completed file write and only its public report. Windows-target Clippy and formatting passed locally. The Windows runner must verify the cancelled report, exit 130, broken pipe exit 141 and retry effects. The original native run rejected all output even after the write.
