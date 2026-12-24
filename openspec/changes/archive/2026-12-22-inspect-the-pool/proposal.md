# Proposal

## Why

Inspecting the pool currently drops serialized state into the conversation. Someone checking a modeled report or tracing which relationship kept a note needs an interface that preserves their draft and distinguishes private work from confirmed public words.

## What Changes

- Replace the idle `/parts` dump with a read-only panel for roles, current availability, session focus and last modeled reports, including archived peers.
- Add `/relationships [ID]` for membership, liveness, formation and activations, and paged history and notes.
- Open the same panel with Ctrl+P from an idle draft. Keep the busy roster immediately available and leave priority input to cancellation and permission prompts.
- Verify the views in real terminals and update the commands, sessions and memory guides.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `command-registry` exposes the new relationship command and preserves busy behavior.
- `chat-harness` adds rendered pool inspection without changing the conversation.

## Impact

Changes interactive terminal routing, rendering, local test fixtures and documentation. Uses the runtime's checked pool and relationship projections. No changes to storage, actor permissions, models or private review data. Dream actions follow separately.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
