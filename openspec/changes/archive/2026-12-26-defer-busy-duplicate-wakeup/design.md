# Design

## Context

Publishing a receipt precedes the end of a short access transaction. An overlapping scheduled command must not interrupt a live receiver's transaction or open another inbox.

## Decisions

The ordinary service lock decides ownership before a scheduled invocation inspects the registration or the due work. Retain it through the eligibility check and transfer that very file to the scheduled receiver. Do not acquire a reader's presence lock or write status on stale, mismatched or empty work. Keep genuine lock and data errors visible to the caller.

## Integration contract

The scheduler supplies the existing opaque key and selects one user. Only a command that has won the exclusive gateway lease may proceed to the local job and inbox. Existing OS registration, active receiver status, stored record versions and provider authorization remain unchanged.

## Risks / Trade-offs

A command briefly holding the service lock could contend with ordinary startup. Keep the checked eligibility read local and short. No wait, timer, new background process or retry of external effects is required.
