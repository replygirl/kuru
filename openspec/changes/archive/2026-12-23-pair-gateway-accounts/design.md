# Design

## Context

The session driver and interactive interface enforce workspace and tool authority after an account has reached a session. A new adapter must first establish which workspace it may ask to open. It also needs a stable address across reconnects. These decisions precede any project read.

## Goals / Non-Goals

Keep the decision independent of transport and filesystem code. A checked serialized record lets a local caller use the existing private publication and locking discipline. This step has no connection credentials or user-facing command.

## Decisions

1. Represent the installation, account, conversation kind, room and optional thread with separate fields. A room-only key would merge senders in groups. Display names are unsuitable as authority because they can collide or change.
2. Return a notice ticket before yielding a usable target. Setting a boolean while attempting a send would open memory after an ambiguous or failed delivery. Scope the ticket to one binding and recheck it against the current record.
3. Keep session allocation with the session driver. Reserve a fresh binding until the driver records its newly created ID. Redirecting to an existing session requires a presented audience, destination and a matching live binding. Automatic continuation could expose an earlier direct conversation to a group.
4. Designate at most one direct approver per installation and workspace. A broadcast would disclose tool requests to unrelated accounts. Approval rights and ownership remain separate. Recheck revocation when processing an answer.
5. Keep one small, versioned access record per private user store and validate its cross-references on load. Per-transport records cannot prevent two routes in different installations from acquiring the same workspace session.
6. Keep the access record separate from a bounded private window of authenticated event times, opaque delivery IDs and binding IDs. A journal belongs to one session. A moved or recreated route must first reject a delivery already seen on another binding. Record a monotonic lower time bound when expiring rows or advancing past capacity so a late arrival cannot turn an evicted event into a fresh one.

7. Decode each installed identity and its events at the gateway boundary, including original identity and event time. Wire text cannot supply authorization coordinates. Routing raw JSON through the terminal would give each caller responsibility for interpreting group and bot semantics. Treat ordinary messages as text and carry only an opaque reference for an optional attachment. The transport may download it only after authorization.
8. Produce bounded, plain reply payloads at this same boundary. Count platform units while escaping special characters, preserve the room and thread, and suppress mention expansion and link previews. Delaying escaping until after a common byte split can create oversized requests or partial escapes.

9. Persist the original invitation delivery ID and the later of the local grant time or platform event time. Accept only strictly newer events. A platform's coarse second can group an immediately following message with a grant. Prompt the sender to resend in that case. Apply the same strict time guard to a named group's enablement. Simply seeing a valid account now could release older traffic never authorized for storage.

## Operational surface

The new package follows workspace tasks and participates in the native package inventory, blocking-call audit and 95% coverage gate. No background process or network listener is introduced.

## Integration contract

A transport supplies authenticated identifiers, group addressing and an observed delivery acknowledgement. The local caller publishes a verified record under lock before acting on any new decision. A record contains routing coordinates, local authorization, pending invitation codes and session bindings. Message bodies, adapter tokens and tool previews have no fields in it.

## Risks / Trade-offs

- [Unknown senders fill storage] → Cap outstanding invitations and expire them. Enforce the private publisher's byte limit before use.
- [Revocation during a request] → Check the exact pairing and binding generation at each handoff and reject stale confirmations.
- [Workspace replacement] → Record both the identity of the selected root and its resolved project scope. The local caller must compare them with a newly checked retained workspace before admission.
