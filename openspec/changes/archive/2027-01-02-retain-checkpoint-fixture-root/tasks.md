# Tasks

## 1. Exercise file recovery with one directory identity

- [x] 1.1 Share the canonical project root in `apps/kuru-tui/src/ui/runtime_tests.rs`. Run the TUI recovery case, the async test guard and Windows-target lint. Require the native Windows PR job before merge. The archive commit follows this one.

## Evidence

- The Windows job reached the newly added fixture and refused the mismatched project root. Its attached-session ConPTY scenario passed.
- With one retained directory, Windows x64 target Clippy and formatting passed. The complete TUI library passed on macOS Arm64 with 558 enabled cases, including the recovery test and cleanup guard. One opt-in test was ignored. Native Windows execution of this correction awaits the next PR run.
