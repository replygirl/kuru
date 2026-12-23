# Proposal

## Why

An interruption can erase a completed write's receipt from the calling part's history. A stalled parallel read can also force the user to stop the whole turn, obscuring what its siblings did.

## What Changes

- Keep one private result per proposed call in its own session, preserving completed results through interruption and distinguishing stopped, unstarted and uncertain calls.
- Allow a user to stop one running parallel read from its card. Keep its siblings running and return all results in proposal order.
- Align tool events, cards and JSON reporting with the same settled outcomes. Preserve existing admission, tool authority and cleanup barriers.

## Capabilities

### New Capabilities

### Modified Capabilities

- `parallel-tool-execution`: Preserve individual results through failures and interruption, and allow scoped cancellation.
- `tool-cards`: Show distinct per-call outcomes and offer cancellation for a running parallel call.
- `headless-run-stream`: Report individual outcomes without disclosing private receipts or replaying work.

## Impact

Touches the runtime's batch dispatch and private session history, connector read cancellation, the terminal and JSON event consumers, and their docs and fixtures. Adds outcome variants to the event contract. Requires no new runtime service, control API or tool eligibility change.

## Surfaces

- [x] interactive — a user-visible/interactive surface (UI, TUI, CLI UX)
- [ ] deploy — deploy/runtime/CI-execution topology (infra, Dockerfile, workflow runtime, secrets, bind address)
- [x] integration — a third-party/external contract (SDK, OAuth, schema/id-type reconciliation)
- [x] agent-behavior — prompts, tools, model routing, or agent output shape
