# Design

## Context

A registration precedes dispatch. It remains live through the handler's
result and is distinct from a retained receipt. An outcome query on a
second attachment must still detect a departing peer while the first
worker runs.

## Goals / Non-Goals

Share existing progress evidence with that query without inferring
commit or absence from activity. Preserve the exact registration key,
post-settlement evidence and SQL uncertainty fences.

## Decisions

- Store a request counter for each active registration. Snapshot the
  original counters on entry to the wait. A count keyed only by view
  could be advanced by sibling writes. A shared counter across duplicate
  requests would let one worker mask a stall on another attachment.
- Reuse the authenticated coalesced progress frames. Split the stream
  for calls that must concurrently watch the peer. Ordinary dispatch
  keeps the direct write path.
- Use separate SQL inactivity windows for positive probes and guarded
  proof. A shared remainder would force a short lookup to fail after
  an otherwise productive wait.

## Risks / Trade-offs

- Lost final reply → preserve all existing receipt and claim checks.
- Busy service → retain counters only for active registered workers
  and bounded concurrent waiters. No growing progress queue.
- A client drops mid-frame → a querying peer can end its wait at once.
  Accepted writes still finish independently and must not be replayed.

## Integration contract

Use protocol 2.2 together with SQL progress. A newer owner that requires
this feature rejects unsupported peers at the private handshake.
