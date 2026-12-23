# Proposal

## Why

Windows job 158498224905 completed 61 of its final 62 tests, then reported no progress for thirty minutes while the unavailable-MCP privacy fixture remained open. The parent CI deadline provided no indication whether discovery, the actual turn or memory reopen stalled.

## What Changes

- Give the real HTTP and memory fixture in `packages/kuru-runtime/src/review_tests.rs` named stage diagnostics and bounded cleanup, retaining the existing checks before and after reopen.
- Keep the existing turn instrumentation and the provider, tool, persistence and privacy behavior.

## Impact

Only the fixture's stall reporting and cleanup change. A timely run still uses a real MCP endpoint, a failing native command, an isolated provider and real memory.
