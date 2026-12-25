# Proposal

## Why

The Ubuntu terminal test on 41edc69be aborted the application on a Tokio worker after a streamed state report (job 159276396058). The parent turn, dispatch and persistence futures keep nested tool state in their callers. Debug builds can exhaust the worker stack before the tool receipt and final answer arrive.

## What Changes

- Keep the large tool futures out of their callers and bound temporary storage when they are first polled. Keep the same runtime, worker stack size, cancellation, order, diagnostics and checked memory writes.
- Verify the actual streamed state report through the existing PTY and actor tests.

## Capabilities

### Modified Capabilities

## Impact

Runtime turn and tool dispatch. No change to supported tools, protocol, command syntax or deployment.

## Surfaces

- [x] interactive — the terminal remains usable after the tool
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
