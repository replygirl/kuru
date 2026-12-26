# Proposal

## Why

The terminal can show live MCP resources and prompts. A person needs an explicit way to bring the text into a conversation without treating server messages as instructions or giving another client access to local commands.

## What Changes

- Recognize a listed resource reference in a local draft and an explicit prompt command with string arguments. Leave quoted examples, pasted code and expanded text alone.
- Fetch under the current session's driver with foreground permission review and cancellation. Bind success to a single unmodified submission and display the alias and filtered text.
- Keep unexpanded draft history and verify prompt and resource behavior in a real terminal against an isolated server.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat-harness` gains explicitly submitted MCP content as ordinary user text.

## Impact

The terminal command registry, composer and queue, a small runtime entry point for checked fetches, native tests, public commands and MCP reference. No protocol revision, persistence shape or permission default changes.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
