# Design

## Context

Membership IDs, names, roles and instructions already have a durable representation. The actor table supplies live requests, work delivery and memory capabilities. The same profile is used for dreams and foreground turns.

## Goals / Non-Goals

**Goals**

Keep unit meaning separate from actor availability. Preserve isolation, idempotent replay, eligibility and direct-message limits. A person must be able to see why an unvoiced unit affected an outcome.

**Non-Goals**

This increment leaves built-in mappings, roster changes, version adoption and user-provided files unchanged. No additional provider, service protocol or database dependency.

## Decisions

1. Keep declarations keyed by the existing identity. An omitted entry means an ordinary peer. A non-person unit carries a bounded degree and a named effect on an eligible participant. Only explicit peer voice opts it into an instruction, a request and private memory. The current roster retains stable seed bytes. A new storage format for every peer would disturb older stores.
2. Represent a centre as a reference to a member, an outside degree or absence. Inner groups name existing identities. Reject dangling or circular references and duplicate parents. Reachability is a constraint on delivery, independent of visibility and without supervisor privileges.
3. Route only through the checked actor set. Restrict recipients, direct work, relationships and dream participants, including after a reload. An explicit request for a silent identity returns a named refusal.
4. Apply a declared effect through current activation with existing direction precedence and eligibility. Expose measured degrees as typed public events and replay them without rerunning any part. Default profiles pay no additional inference or storage round trips.

## Risks / Trade-offs

- **Disappearing checks**. Exercise alternate profiles through dispatch and serialization, including explicit targeting and membership on a reopened store.
- **Provider disclosure**. Trace real requests, consultations, dream participants and namespaces. Reject attempts to join private histories.
- **Compatibility**. Compare built-in goldens and run native routing and terminal behavior tests without changing the reference profiles.

## Operational surface

Existing interactive, stream and stored event readers receive a bounded unit description for modes with these declarations. Default profiles emit no additional events. There is no new bind address, connection, secret, engine requirement or platform-specific binary.
