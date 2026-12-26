# Proposal

## Why

The MCP process fixture also opens real project memory in this test process.
The teardown guard identified seven async tests outside the file's cleanup scope.

## What Changes

- Wrap the remaining tests in `apps/kuru-tui/tests/support/mcp_serve.rs` in the memory test support closing scope, keeping the subprocess assertions and driver checks.

## Impact

Only test lifetimes change. Keep the existing guard, grant cases and failure paths enabled.
