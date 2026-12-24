# Proposal

## Why

An editor driving a session needs to manage saved sessions through the same checked driver. A switch must protect the next conversation from the old client's observers, credentials and queued prompts.

## What Changes

- Add an original-client operation for listing a bounded catalog page, creating, resuming, renaming, removing, restoring, forking and closing a session.
- Use the runtime's existing selection, workspace, lifecycle and public fork checks. Publish a fresh connection generation at a changed session before returning its identity.
- Test local subprocess clients, authority failures, busy and failed switches, and document the protocol.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-control` gains original-client session management and a selection boundary.

## Impact

The native session driver, CLI endpoint, protocol reference and process fixtures change. Storage, workspace trust, credentials and the permission evaluator retain their current ownership.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
