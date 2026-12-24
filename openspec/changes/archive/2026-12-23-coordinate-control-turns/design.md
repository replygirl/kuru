# Design

## Context

The host retains the driver independently of individual clients. Only one local turn runs at a time. The terminal already has a checked inbox with a ticket for each proposed addition.

## Goals / Non-Goals

**Goals** include shared order, per-client return, explicit drive grants, nonblocking delivery and cancellation by exact active identity. Review authority, session management and the terminal adapter are separate increments. No changes to inference or worker selection.

## Decisions

Keep the queue with the host. Accept immediately when idle, otherwise retain an identified waiting submission with its source. A successful turn promotes the next item while still holding the state lock. A failed or cancelled turn returns every unsent ID to its own surface. An input which misses the last request becomes a prompt ahead of ordinary queued entries. Use the existing inbox for admission and withdrawal so hooks see the original input boundary.

Publish IDs and order, keeping draft text local to its author and in the host's pending work. Clients retain drafts until admission. Private dispositions use reserved bounded capacity so a saturated client can neither block the driver nor cause another client to lose a return. Explicit detach withdraws waiting drafts and reports their IDs. Transport loss withdraws them too. Admitted work belongs to the driver.

## Risks / Trade-offs

- A late signal could hit another turn. Match the active UUID before touching its token and keep completion authoritative.
- Self-declared authority could widen access. The original foreground client alone can grant drive access to a live connection ID. The grant ends at disconnect.
- An input can be claimed during disconnect. Withdraw only while its existing ticket is pending, preserving the owning checkpoint through settlement.

## Integration contract

JSON-RPC methods expose connected client IDs to the host, drive delegation, submission, cancellation and additional input. Observers see ordered references and public events only. A sender keeps the original text and correlates its private dispositions by ID. Permission and workspace choices stay unavailable until a separately authorized reviewer exists.

## Operational surface

Continue on private same-user IPC with one host per checked session and up to 16 clients. The two local endpoint proofs and existing credentials stay private. The queue is in process, with 64 waiting entries and the existing per-prompt byte limit. No network binding, container, background service, new secret, binary or target dependency.
