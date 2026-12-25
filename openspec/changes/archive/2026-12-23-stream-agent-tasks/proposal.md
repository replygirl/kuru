# Proposal

## Why

A caller should be able to see public progress on a long turn, lose the connection and watch the same turn again. A shared progress slot may be reused for a different caller, including a caller that chose the same message ID.

## What Changes

- Serve authenticated A2A 1.0 SendStreamingMessage and SubscribeToTask over JSON-RPC server-sent events on root and part endpoints.
- Start with the checked task. Bind subsequent replaceable public previews to that worker only. End with the settled journal outcome or an explicit evidence error.
- Keep admitted work alive across disconnect. Preserve cancellation and two-signal cleanup with a live subscription.
- Advertise streaming on the actual cards and document reception and recovery.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat-harness` serves streaming agent task updates and checked resubscriptions.

## Impact

Runtime ingress, isolated runtime and native HTTP fixtures and public protocol documentation. No provider events, private reasoning, external control API, new wire operations or stored task format. Outbound stream handling is separate.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
