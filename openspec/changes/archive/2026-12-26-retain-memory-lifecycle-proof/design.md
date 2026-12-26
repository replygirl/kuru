# Design

## Context

A checked owner opens the supervisor and its pool. A replacement, installer or cleanup worker can only proceed when the exact earlier object has been reconciled. Several internal paths borrow an optional value, prove it, then select it again with an assertion at the point of use.

## Goals / Non-Goals

Keep the same activation, connection lifetime, protocol errors, cleanup and no-replay behavior across both native paths. Do not acquire a new lease, change guard drop order, reissue an operation or broaden read authority.

## Decisions

- Carry the checked handle or stop through the current error type. Repeating a lookup with a default would let an unverified stream or lock authorize publication.
- Preserve the drop-based transition for owned SQL sessions, locks and in-flight RPCs. A dereference of a privately constructed owning wrapper may use a local, reasoned assertion if only consuming the wrapper can empty it. Changing the SQL executor interface would add new ownership transfers without improving validation.
- Treat each mutex according to its update. A single retained child handle can be recovered while a compound update must remain unknown or fail closed. A uniform recovery default risks overlooking a partial acknowledgment.
- Cover progress, candidate and session outcomes together. The service selects all three before generic dispatch. Preserve the existing terminal observations, including uncertain replies.

## Risks / Trade-offs

- [Early return] → Keep post-spawn cleanup with the retained owner and await every existing close operation before releasing the lock.
- [Dropped reply] → Verify retries read the same checked outcome and cannot write a second copy.
- [Platform-specific path] → Exercise host-native process fixtures and Windows-target analysis. Name outstanding native behavior explicitly.

## Seam ownership

`server` and `provision` retain the child and its activation guards. `store`, `pool` and `backup` own open, checked-out sessions and backup staging respectively. `service` and `facade` retain transport and driver authority. Only the existing receipt tracker and owner can settle accepted work. No file, schema or protocol migration is involved.
