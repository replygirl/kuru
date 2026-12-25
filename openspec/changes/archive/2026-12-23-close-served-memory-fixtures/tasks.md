# Tasks

## 1. Close the shared test scope

- [x] 1.1 Repair the unscoped tests in `apps/kuru-tui/tests/support/mcp_serve.rs` and verify the teardown guard that detected them.
- [x] 1.2 Exercise real stdio permission denial, delivery, cancellation and active driver cleanup on the integrated branch.

## Evidence

The macOS source guard named seven tests before the fix. It passed afterward
with all eight served MCP process tests, including delivery after a lost
reply, preflight refusal, interruption and driver recovery. The integrated
CLI passed host Clippy. Native Windows and Linux runs remain PR checks.

The wrapped tests reached main with the fixture file itself, in the change that
serves pool state over MCP (#435). This archive only records that repair. The
change it is filed with makes no edit to `apps/kuru-tui/tests/support/mcp_serve.rs`.
