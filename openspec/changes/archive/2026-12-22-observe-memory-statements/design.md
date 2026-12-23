# Design

## Context

The pool records an acquisition while its future is still alive. A typed
failure must preserve that record, and a timeout after dispatch must still
go through the store's existing uncertain-write reconciliation. A detached
write worker can finish even after its client leaves.

## Goals / Non-Goals

Give active SQL work a full silence interval after each measurable step.
Keep the query limit, SQLx ceiling, authentication policy, ownership,
result identity and receipt checks. Avoid activity from another operation
or a polling loop masking a stalled statement. Do not redefine backup
publication or outcome proof.

## Decisions

- Keep the nested pool scope and update one timestamp shared with its
  nested queries. A new timer per row would add work on every streamed
  result. Recheck the timestamp when the original timer fires instead.
  An explicit absolute deadline suppresses that operation's renewals.
- Observe SQLx results at the existing pool boundary and wrap checked-out
  connections with a typed executor for transactions. Avoid duplicate
  SQL, extra round trips or a protocol proxy. Actual query results
  advance work. Repeatedly looking up the same session does not.
- Share one counter only with each request's explicitly owned write
  worker. Existing coalescing sends at most one changed count a second.
  A process-wide counter would let unrelated traffic extend the wait.
- Use the next protocol minor. An older client rejects progress outside
  history and could mistake a successful mutation for a lost reply.
  Some existing clients echo a discovered owner version. The integrated
  release must therefore also change the private major and ensure new
  clients advertise their own supported version. That compatibility
  change is coordinated with the upstream history protocol work.

## Risks / Trade-offs

- A writer spends longer under contention → each unproductive wait still
  expires. Authentication failure remains terminal. No automatic retry.
- A reply disappears → keep the write alive through settlement and
  require exact evidence before further mutation.
- Ordinary fast queries pay observation cost → bounded scalar state,
  no unbounded queues, no per-row messages and no extra SQL.

## Operational surface

Keep the private local transport and the current storage schema. A client
and owner on incompatible versions must finish existing sessions before
a different owner starts.

## Integration contract

Only an increasing count for this request and owner can renew a reply.
It cannot prove success, absence, a session claim or cleanup. Unchanged
session observations cannot count as SQL progress.
