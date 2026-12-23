# Proposal

## Why

Long prompts need the same correction and selection controls as other text
fields. Recalling a useful prompt after reopening the terminal currently
requires finding its conversation, where a custom command may already have
expanded to different text.

## What Changes

- Move, select and erase by word and undo or redo whole edits. Keep paste
  boundaries, queue ownership and Ctrl+C intact. Copy and cut a draft span
  through the existing explicit terminal clipboard writer.
- Save submitted composer prompts under the dispatching session in private
  project memory. Browse active sessions with this session first. Show the
  source session, matches, no results and history limits during recall.
- Exercise the controls and project isolation with embedded memory and
  real terminal fixtures. Describe retention, exports and controls.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-composer` gains grouped editing and bounded project prompt recall.
- `project-memory-service` gains a read of session-attributed composer submissions.

## Impact

Changes the terminal app, memory facade, bounded store read, local protocol,
native terminal tests and user references. The existing checked append and
message indexes need no schema migration. The added read requires a protocol
minor update so a newer client refuses an older owner before issuing a call.
No new dependency, provider behavior or authentication path.

## Surfaces

- [x] interactive — draft editing, recall and search
- [ ] deploy
- [x] integration — terminal key transport and private memory protocol
- [ ] agent-behavior
