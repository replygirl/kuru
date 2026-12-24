# Design

## Context

The connector already validates the configured URL, card, text capability, header references and full request before the first authenticated POST. The runtime owns the acting part's cancellation and effect marker. The ingress now exposes A2A 1.0 task streams and public status.

## Goals / Non-Goals

Keep a single exchange under the same permission. Make it safe for an interrupted caller to determine a confirmed outcome without asking a model to choose a task or issue another send. Public control, cross-alias discovery and new user-visible commands remain outside this boundary.

## Decisions

Retain one checked endpoint and header map in PreparedA2a. Recheck the tool root before each dispatch. Pass the runtime's cancellation signal into the exchange so it can await a verified cancellation. Dropping an arbitrary send future would lose the only task evidence before cleanup.

Share the existing split-line handling for UTF-8 and CR/LF with the MCP reader. Leave JSON framing, byte accounting, cursor rules and status handling with their own protocols. A stream may replace previews over time. Retain only bounded artifact data and expose settled text or a fixed failure category.

Correlate JSON-RPC identifiers, context and task on every hop. After a lost acknowledgement permit a bounded context-filtered listing only when it identifies the exact sent message once. Recover an active task with at most one new subscription and an authoritative read. A replay of SendMessage could duplicate external work.

## Risks / Trade-offs

An incomplete page, conflict, missing proof or stalled transport may leave a task unresolved. Keep that visible and never infer that it is safe to send again. A stale workspace precludes a follow-up even if a valid task address was returned earlier. Reject peer-controlled diagnostics and reflected credentials before public or private tool projection.

## Integration contract

Use the [A2A 1.0 JSON-RPC binding](https://a2a-protocol.org/v1.0.0/specification/) for SendStreamingMessage, SendMessage, SubscribeToTask, GetTask, ListTasks and CancelTask. Header credentials remain bound to one configured URL. A new exchange gets new message and RPC IDs. Every recovery call has its own RPC ID and no request carries additional actor history.

## Operational surface

Keep environmental credential references and the existing permission evaluator. No operation requires a new configuration field. The original direct path stays available for peers without streaming. Document recovery limits and how to treat unknown outcomes.
