# Design

## Context

1. A draft is clipped to the full share and then encoded as JSON. The clip marker leaves about 16 spare bytes, so a few escaped characters overflow it. The fallback then assumes that every byte needs six.
2. A directly addressed turn skips the shortlist selection but still runs its bookkeeping.
3. The engine uses either an actor's mail or the request, never both. A member skipped by the shortlist keeps its mail unread, so an invitation finds mail and drops the request.
4. The key of a received contribution hashes the history namespace. A layout change moves that namespace and leaves the row behind.
5. A relationship has no place in the containment map, so no protected unit is reachable from its ID.

## Goals / Non-Goals

**Goals:** Correct each cause where it is and record what was left out.

**Non-Goals:** New limits, a different selection order, or any new permission for a unit or relationship.

## Decisions

- **Scale the excerpt by the expansion it measured,** and repeat until it fits. A sixth of the space remains the floor, because no byte needs more than six. Subtracting only the overflow was rejected: it starves text that is dense with escapes.
- **Mark the plan as addressed.** The addressed part still clears its own misses, and no other count changes. A focus is still a shortlist decision, since the other places are chosen.
- **Return the cause of each join with the invited part.** Only a relationship invitation adds the request before the mail. A part that joined for its mail was contacted by a peer, not by the request.
- **File received contributions by scope, mode and unit ID,** as note corrections already are.
- **Record an omitted contribution as its own movement** next to deliveries, with the sender and recipient and no text. It is not counted as a delivery.
- **Ask every member of a relationship.** One outside member is enough to refuse, so a mixed relationship cannot carry a message across a boundary.
- **Keep the documented bound for built-in member drafts.** The specification requires it, and correcting the first defect restores nearly the full share.

## Risks / Trade-offs

- An older Kuru shows an omitted contribution in a stored turn as withheld.
- A store written by an unreleased build can hold contributions under the old key. A unit formed there reports them missing until it is formed again.

## Operational surface

The change stays inside the running Kuru process and its terminal. It adds no listener, address, container, secret, connection or binary. The activity line uses the existing panel on every supported platform.
