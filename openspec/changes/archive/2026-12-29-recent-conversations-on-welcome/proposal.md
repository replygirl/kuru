# Proposal

## Why

The welcome screen advertises recent conversations but shows generic commands. Seeing the last public prompt, mode and time makes it possible to recognize and resume a project conversation without remembering its ID.

## What Changes

- Load a short, bounded list of recent active conversations for this workspace when the interactive welcome is visible.
- Show a single-line public prompt preview, actual mode and recorded admission time where available. Leave missing data unlabeled or indicate it is unavailable.
- Resume a clicked session through the existing selection path, with a keyboard route through the session picker.
- Keep first paint and editing independent of the read. Preserve ordinary controls on empty, compact or unavailable views.

## Capabilities

### New Capabilities

### Modified Capabilities

- `session-lifecycle` — identify recent conversations on the interactive welcome screen and safely resume a displayed choice.

## Impact

The runtime supplies a read-only projection from the existing catalog and public transcripts. The terminal renders it and routes selection. Terminal reference and session guides change. No schema, credential, inference or deployment changes.

## Surfaces

- [x] interactive — terminal conversation controls
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
