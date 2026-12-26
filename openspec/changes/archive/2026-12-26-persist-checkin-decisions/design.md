# Design

## Context

See the proposal. The gateway owns access and delivery records in its private directory. A conversation can be revoked without restarting the gateway. Session records belong to one project and cannot represent a limit across projects.

## Goals / Non-Goals

Expose the same off policy in the terminal, command line and authenticated receiver. Keep schedules and receipts private to the selected local user. The first opt-in and the transport that consumes it follow separately.

## Decisions

- Keep one bounded schedule and separately numbered completed receipts. Rewriting a growing history on every message would add unbounded work and put the prior evidence at risk.
- Hold the existing short gateway access lock only for local state transitions. Carry a distinct dispatch lease over an entire attempt so a second invocation can inspect state and turn off contact without recovering live work.
- Persist the outcome before retiring its pending record. An interruption after the send has started cannot safely authorize another send.
- Publish off before unregistering a wake-up. A stopped timer alone cannot cancel a run that has already started.
- Use the selected user directory from startup for every surface. Inferring it again after the user changes a default can affect the wrong person.

## Operational surface

Local inspection, personal limits and off use the existing selected profile on the supported macOS, Linux and Windows builds. They bind no port, need no container and require no account or provider secret. A receiver processes an explicit off message over its existing authenticated channel. Tests use isolated accounts and synthetic control programs. A cleanup request names only the opaque registration ID, using the current user's native scheduler.

## Integration contract

The local CLI can change daily limits. A terminal command can stop one binding or all. The gateway accepts only a checked address and the explicit off words, applying the current permission for that destination under the same short lock. No actor, tool, repository configuration or remote message can increase a limit or opt into contact.

## Risks / Trade-offs

- [A receipt already exists after interrupted cleanup] → Compare it with the settled decision before allowing another transition.
- [Malformed or partially replaced data] → Refuse the affected operation. Never reset the ledger to empty.
- [Dispatch races an off reply] → Stop by current binding and repeat permission and cap admission before the single authorized send.
- [The scheduler cannot remove a job] → Keep the off decision, report the failure and allow a later retry.
