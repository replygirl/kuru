# Design

## Context

Dolt assigns sequences shared by sessions and branches. A promoted row can precede an already visited live sequence. Only the selected project service owns the writable store. A verified restore preserves logical history while replacing physical authority.

## Goals / Non-Goals

**Goals**

Keep inspection deterministic, paged and scoped. Reuse the typed decoder and current row/byte limits.

**Non-Goals**

Search, actor retrieval changes, a revision browser, new mutations, or a second identity index.

## Decisions

Use the signed sequence in a logical namespace. The owner and record kind select private history or notes at the captured layout, including after an exchange of physical names. An index keyed to physical rows would drift when layouts move.

Pass the authorized namespace and optional session with each request on the privileged facade. Keep these operations off actor grants. A bare ID conveys no read authority.

Issue stateless continuation data bound to the checked physical project, instance, selected branch, scope, direction, commit and last row. Check the revision against the current branch and read its immutable data on the existing pool. A live offset could miss a promoted record. Long-lived transactions or service handles would retain resources across human think time.

Reuse the owner service read classification and explicit typed failures. Record the revision and whether the selected view has advanced on both exact and paged replies.

## Risks / Trade-offs

- Old schemas lack format or session columns. Select only recorded fields for the captured version and preserve absent evidence.
- Revision expressions cannot accept a placeholder. Validate the exact Dolt hash alphabet and ancestry before use.
- A large row can exceed the reply budget. Bound payloads, account for JSON cost and fail explicitly if one complete record cannot fit.
- Reopened allocators must preserve deleted high sequences. Exercise this directly before relying on allocator behavior.
