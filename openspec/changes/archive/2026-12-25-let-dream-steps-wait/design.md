# Design

## Context

The gate was a read-write lock. A waiting writer makes such a lock refuse new readers, which is why an earlier version of this change was withdrawn in review: during a backup it refused every other session, and the queued step outlived a client that had already given up.

## Goals / Non-Goals

**Goals:** ordinary requests never wait for a publication and are never refused because one is waiting.

**Non-Goals:** publishing during a backup, a fairness guarantee for steps, or a time limit in the owner.

## Decisions

- **Counters in place of the lock.** The gate counts running requests and backups and records whether a step is running. A step looks at them, and if it must wait it registers for the next change and looks again. The end of a request wakes it. Nothing polls and nothing is queued.
- **Backups are marked.** Backups are required to run beside ordinary writers for as long as they need, so a step must not wait for one. The start of a backup also wakes a waiting step, which is then refused.
- **The connection is watched only during the wait.** Losing the client ends the wait. Once admitted, a step finishes, because its effect must be provable.
- **Settling is not exclusive unless this owner was closed.** A cancelled or published decision changes nothing on an owner that was never prepared for it.
- **Opens leave a live coordinator alone.** The coordinator holds the publication locks of both stores and its record from before the first step, so they are held through the wait. An ordinary open that finds a record tries to take it over. If it cannot, and a coordinator holds the lock exclusively, the open attaches and recovers nothing. The new session is then like one that was already open. The operating system releases the lock when the coordinator's process ends, so an abandoned decision is still settled by the next open. The shared form of the lock belongs to standalone readers and does not count as a coordinator.
- **The locks are not released during the wait.** They keep a second coordinator and standalone readers out, and an owner checks the record when it admits the step.
- **Cancellation races everything before the decision.** Dropping the pending call closes its connection, which ends the owner's wait. The decision is then settled as cancelled over a new connection. A step that the owner had already admitted finishes first, and the cancellation follows it.

## Why the two cannot deadlock

A deadlock needs a running request that waits for something the publication holds.

- A waiting step holds nothing in the owner: no lock, connection or place in a queue.
- The coordinator holds the publication lock files of both stores. Every other user only tries those locks and fails if they are taken.
- The coordinator's session holds the dream lease. Inside an owner a request only tries the lease.
- The coordinator also holds its own session's write lock. That lock is in the client, so a request behind it has not been sent and is not running in the owner.
- An owner never sends a request to the other owner, so a running request in one store does not depend on the other.

If a running request stalls for another reason, the coordinator's existing reply limit ends the exchange. Its connection closes, and the owner drops the wait.

## Risks / Trade-offs

- The project owner is prepared first. While the personal owner's running requests finish, the project owner already refuses new work. That lasts as long as those requests, and no longer than the coordinator's reply limit. Preparing the personal owner first would only move this to the store that every project shares.
- An owner that is never quiet keeps a step waiting until the coordinator gives up. The dream is then cancelled, as it was at once before.
- A request that writes while the dream waits moves the store's revision. The step's own check then refuses it, and a mixed dream is not tried again. Waiting mostly helps against reads.
- A session opened while a decision is live is not told that it was. If the coordinator's process then ends without settling, the session's requests are refused until the next open, as for sessions that were already open.
