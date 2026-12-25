# Design

## Context

Dispatch currently makes a shorter tool slice for non-speaking requests after checking the workspace policy. It maintains the true actor, call budget, permissions, expiry and private receipts across phases.

## Goals / Non-Goals

Converge the offers and checked dispatch on one slice. Keep explicit alias configuration, peer routing and internal messages intact. No standing worker identity, autonomous exchange or extra grant type.

## Decisions

- Remove the shorter slice. A second filter per phase could disagree with the actual tool offer and create different authority for the selected speaker. Actor-specific cognition filters still apply.
- Obtain the sender from the actor executing the reviewed call. Hash a domain-separated tuple of stable project, session, mode, actor and alias values into the opaque context. Raw IDs would reveal local session or topology data. Actors cannot supply a context override.
- Leave peer contributions to the existing mode policy. Forwarding raw tool receipts together with a draft would bypass the part's authority over its own history.

## Risks / Trade-offs

Earlier tool availability can consume the budget before speaking. The single allowance and deterministic ordering make this visible. The new context starts a fresh conversation with previously contacted aliases. It prevents continued exposure of caller identifiers and keeps different aliases separate.

## Integration contract

Use the existing approved A2A client. A client still sends `ROLE_USER` under the [A2A 1.0 role definitions](https://a2a-protocol.org/v1.0.0/specification/). Only an opaque context and the expression authored for the destination accompany the protocol envelope. All permission refusals precede discovery.

## Operational surface

Configured aliases can receive requests during peer work and deliberation. The mode's workspace policy and alias permissions remain the controls. Native fixtures use local servers, synthetic inference and isolated stores.
