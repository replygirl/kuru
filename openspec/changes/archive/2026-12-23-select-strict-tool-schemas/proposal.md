# Proposal

## Why

Both Responses transports currently send every tool as non-strict, including closed native tools with every input required. This passes avoidable argument errors on to users and consumes work inside a turn.

## What Changes

- Select strictness locally per function before measuring and sending the Responses request.
- Represent omittable native arguments as nullable where absence is equivalent. Preserve required values, hook scope and all MCP schemas.
- Document the rule and the remaining local validation.

## Capabilities

### Modified Capabilities

- `provider-tools` — define strict function projection for Responses and consistent handling of optional arguments.

## Impact

Touches connector request and response projection, the existing native tool admission path and tool documentation. No new model routes, storage changes or user settings. Final answer validation follows separately.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — OpenAI Responses function tools and MCP declarations
- [x] agent-behavior — tool argument constraints
