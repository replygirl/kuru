# Design

## Context

The runtime checks the proposed kind and sorted member IDs and stores session focus independently of the common roster. An active relationship already has a private actor with its own namespace.

## Goals / Non-Goals

**Goals**

Kind-specific behavior must be inspectable, validated before activation, and observable in real provider requests. The same canonical edge can reverse its sides.

**Non-Goals**

No new kind names, user-loaded files, built-in reinterpretations, role privileges or permanent supervisory actor.

## Decisions

1. Declare closed, bounded data alongside peering. Check the allowed membership interval within the runtime's two-to-four envelope. Reference instructions preserve the existing prefix and text. Never interpolate actor content as a template.
2. Keep ordered positions with session focus so changing direction leaves the relationship hash and all history intact. Recheck both endpoints, current focus and the mode rules before any delivery. A denial returns to the sender through the existing tool outcome.
3. Evaluate literal cues and fresh member reports with deterministic tie handling. The effective focus and current score participate in the usual facing precedence. Count down on successful turns and avoid persisting speculative changes when a turn fails.
4. Format only validated drafts after the normal visibility decisions, including anonymous and withheld senders. A kind cannot replace body text, invent a contribution or gain access to history.

## Risks / Trade-offs

- **Privacy**. Exercise actual requests with distinct history and note sentinels and deliberately invalid sender output.
- **Compatibility**. Compare the reference bytes, role coverage, focus and canonical IDs for each kind. Decode existing focus data without new mandatory fields.
- **Performance**. Reuse current reports and the active roster. Avoid extra provider or database calls for policy evaluation.

## Operational surface

The existing local executable uses the active mode during /relate, /focus and ordinary turns. There is no new listener, API credential, external worker or native dependency. No change to the supported platforms or command syntax. Domain errors use the existing command or peer result paths.
