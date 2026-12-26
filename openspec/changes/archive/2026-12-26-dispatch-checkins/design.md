# Design

## Context

A foreground receiver owns the service lease. A registered session may also have a private driver on another connection. The owner of the plan controls dispatch and the session owner controls model admission.

## Goals / Non-Goals

Use the selected mode, existing actor visibility, current workspace configuration and a public response. Keep registration, operator credentials and offline launch outside this change.

## Decisions

- Start due checks with the existing receiver and pace them at minute resolution. Avoid interrupting incoming reads for a timer tick, opening another socket, or adding a separate resident service. Process a bounded snapshot of due plans.
- Use the existing dispatch lease from reservation through publication. Keep provider and delivery waits outside the short state lock so another command can stop contact during a turn.
- Recheck target, exact purpose, timestamp and delivery identity before new model work. Only a preparing attempt with a live lease authorizes a scheduled handoff. The normal delivery window alone cannot authorize one.
- Pass every turn through the normal permission and workspace checks. No grant enlargement or human review is possible. Only fresh turns with one complete public message can be charged and sent. Do not attach voice or images.
- Recheck the plan at charge. Write the send intent before awaiting the transport and settle once. An unavailable acknowledgment keeps the charge.

## Operational surface

The current receiver can read a local schedule. Operators can still inspect and turn off that schedule, including during active work. An attempt never sends private error details.

## Integration contract

Live and one-shot use the same dispatch path. The latter will authenticate and process held requests before entering it. Keep regular inbound handoffs readable without a scheduled marker.

## Risks / Trade-offs

- [Handoff races a takeover] → Reject stale authority and leave a blocked receipt. No speculative retry.
- [An unrelated message arrives] → Continue the single normal inbox loop independently, leaving ordinary approval handling in that loop.
- [A reply needs multiple sends] → Block publication to preserve one durable charge per message and avoid partial contact.
