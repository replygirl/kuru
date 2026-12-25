# Proposal

## Why

The built-in list places /parents before /observe. The keyboard palette uses lexical order, so a user comparing help and the list encounters different orders. The browser summary for /parts also steals a match from the /mod prefix.

## What Changes

Restore lexical order for the two commands. Describe /parts using ordinary state wording. Check the selected model syntax against the current command contract in the native PTY.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

Only the terminal registry and its existing native fixture change. The command-registry requirement for deterministic completion remains correct. Handlers, aliases and busy decisions stay intact.

## Surfaces

- [x] interactive — terminal command catalog and completion
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
