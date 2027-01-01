# Design

## Context

Conversation adapters make refusal text visible. The permission boundary needs the wire-level refusal marker as well as the normalized completion.

## Decisions

Reject provider refusals in isolated requests while the adapter still knows what the text means. Searching the final string would miss a refusal with a valid label. Normalize the Responses base exactly as the transport does so other origins and paths remain distinct.

## Integration contract

Use native Responses and Chat Completions stream and final response shapes. Isolated calls must fail closed even if there is no prior delta. Regular conversation clients retain their ordinary display behavior.

## Risks / Trade-offs

Changes to a shared parser can affect chat. Recheck non-isolated refusals and existing protocol fixtures.
