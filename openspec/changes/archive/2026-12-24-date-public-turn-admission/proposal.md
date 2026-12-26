# Proposal

## Why

A person reviewing or sharing a public conversation needs to know when each turn started. A revision can contain earlier work, edits or a delayed response. Its commit time cannot date a particular request.

## What Changes

- Record UTC admission time once inside the managed store when it accepts a new public request or an explicit shell transcript entry.
- Return the optional time with the original public turn across reply loss, interruption, later input and reopen. Keep continuations linked to their original request.
- Keep older public records readable with no inferred timestamp. Retain the existing storage, private sealing and user controls.
- Verify native storage, wire compatibility, replay and documentation before adding a separate human-readable export.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-lifecycle` retains the time of a logical public turn.

## Impact

The owned public turn codec, its private service record, historical readers, fixtures and transcript reference change. No new SQL column, provider input, configuration setting, listing query or migration.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
