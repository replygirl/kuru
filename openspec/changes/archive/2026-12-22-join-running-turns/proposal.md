# Proposal

## Why

A correction entered during a long answer can currently reach only the next turn.
By then the parts may have repeated work or acted on stale information. The
person needs a way to add input between requests while retaining the choice to
start a separate turn.

## What Changes

- During a running prompt, Enter offers a message at the next eligible model
  request. F9 queues a separate turn. Preserve the existing controls for
  editing, withdrawing, reviewing permissions and running commands.
- Let the current flow choose among already scheduled requests. Share the
  original operation's budgets, visibility checks and pre-turn hooks.
- Record accepted text at its boundary in the pending turn. Keep its order
  through settlement, retry, session resume, fork and export.
- Send a waiting message first after success if no boundary remains. Restore
  unsent messages on failure or cancellation.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-composer` distinguishes a waiting addition from a queued turn.
- `mode-policy-dispatch` routes additions within a scheduled batch.
- `session-lifecycle` records additions once on the pending public node.

## Impact

This affects the TUI queue, dispatch and transcript, core policy, runtime
request construction, hook handling and retry, and checked memory transitions,
plus native tests and the user guides. The memory service advances its pinned
protocol. Only turns with additions use the new public record format. An older
reader must refuse an unfamiliar record intact. Existing records need no
migration. There is no new provider interface, dependency or headless writer.

## Surfaces

- [x] interactive — composer, queue, public transcript and export
- [ ] deploy — unchanged
- [x] integration — checked memory service protocol and public turn shape
- [x] agent-behavior — eligible peer requests and hook projection
