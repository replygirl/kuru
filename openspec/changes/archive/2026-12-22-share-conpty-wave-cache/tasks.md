# Tasks

## 1. Windows terminal fixture

- [x] 1.1 Pass the warmed cache to the ConPTY wave child in `apps/kuru-tui/tests/windows_terminal.rs`, check for nested cache creation after both terminal runs and retain the sandbox release verdict.
- [x] 1.2 Run Windows-target Clippy and formatting, and record the native ConPTY rerun owed by Windows CI.

On macOS, `mise run //apps/kuru-tui:lint:windows ::: format:check` passed after formatting the path conversion. The Windows ARM failure in job 157997401927 reached the guard through `tmp/kuru-dolt-test-cache`. Native Windows CI must rerun the 80- and 120-column ConPTY cases with the unchanged cleanup depth. Cross-target Clippy cannot exercise them.
