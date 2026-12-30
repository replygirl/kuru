# Proposal

## Why

An empty welcome read redraws the same composer after the terminal background query. On macOS the terminal driver can receive both writes together, so the automatic theme test waits for a query suffix that has already passed.

## What Changes

Skip the redundant repaint and preserve the wake needed for a replacement welcome. Verify the first completed dark frame directly at the query boundary even when a later frame shares its read.

## Capabilities

### New Capabilities

### Modified Capabilities



## Impact

The terminal event loop in apps/kuru-tui/src/ui.rs, its welcome tests and the Unix theme PTY fixture. The theme protocol, settings and session data stay unchanged.

## Surfaces

- [x] interactive — terminal conversation controls
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
