# Design

## Context

A private note has a stable address and an optional classified origin. The owner enforces session writes, grants bound what enters a request, and ordinary peer mail relies on the current route and explicit turn consent. The notes panel already has human inspection and individual forget.

## Goals / Non-Goals

Keep the decisions on those existing paths. Use no new databases, background delivery workers, automatic searches of earlier prose or built-in policy changes. A received message is conversation history. Forgetting a waiting contribution must preclude delivery. This does not recall a message that the recipient already received.

## Decisions

- Stamp an admitted owner's own account at capture. Resolving foreign references on each read would make a tie an unintended read permission. An absent account has no reference at all.
- Keep explicitly offered wording in a distinct transfer row at a current project notes location. Store only the active address and state beside it. A copied ordinary note could be revised or replayed into the wrong channel. Check origin and current holder under the writer lock, moving the row on a pass. Reserve one active record per declared name and session to bound work. Refuse overwriting it.
- Deliver through the existing private session history when that recipient already has a permitted request. A dedicated receiver loop would add dispatches and allow a stale grant to outlive the turn. Recheck routing, attribution, authority, gate and consent. Append the normal recipient message and close the hold together.
- Extend the existing item write operation and service pin. Separate state and message writes would make a lost reply ambiguous. Apply the same owner, branch, layout, session and stale-state checks to the transfer as to the rest of the project.

## Risks / Trade-offs

- Stale or unavailable recipients → retain the waiting item and let the person inspect or forget it.
- Private text entering replay through a tool call → remove private arguments before retaining or projecting them and test captured requests and public activity.
- Grant withdrawal and project changes → check actual live permissions, keep project transfers outside personal locations and scope slots to the session.
- Unbounded state scans → use addressed markers for declared slots, the bounded note selector for recall and no polling on modes without transfers.

## Operational surface

Document the optional declarations and the user-visible actions. Leave the current terminal and CLI command paths in charge of scoped note display, refusal and forget.

## Integration contract

Update the private service pin from 2.18 to 2.19 and test fixture round trips, loss of a real service reply and refusal of a stale marker. Retain schema 12. Prior origins omit the optional fields. No external network or model is required.
