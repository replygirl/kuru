# Tasks

## 1. Diagnose unavailable MCP stalls

- [x] 1.1 Keep `packages/kuru-runtime/src/review_tests.rs` on the ordinary teardown scope, bound the fixture stages, await the HTTP task and preserve all privacy assertions.
- [x] 1.2 Run the real close and reopen, progress and cleanup regressions plus static checks. Record native platform results separately.

## Evidence

On macOS the real unavailable MCP case passed with both histories checked across
close and reopen. All ten progress-wait cases passed, including silence,
advancing teardown and panic. The async teardown source guard passed separately.
Formatting, native Clippy and Windows-target Clippy passed. The Windows runner had
previously stopped printing progress with this case still outstanding. That log
did not identify the stalled operation. Native Windows execution of the changed
fixture remains a PR check.
