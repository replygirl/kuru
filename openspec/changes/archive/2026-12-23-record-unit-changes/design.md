# Design

## Context

Live membership and candidate membership have distinct views. Named events apply to the live view through its checked persistence boundary. The default profile still permits dream additions within known roles.

## Goals / Non-Goals

**Goals**

Keep identity separate from mutable attributes, provide reversible standing and creation, preserve role coverage, and let a person see and undo what happened without seeing private notes.

**Non-Goals**

No new built-in mappings, inferred psychological events, autonomous supervisor, private-history transfer, new provider, service protocol or schema migration.

## Decisions

1. Add a typed set policy and a bounded map of named causes to the unit declaration. A cause specifies actions, not arbitrary code. Screen the text using the same rules as proposed peers, validate all actions together and enforce the live part bound and role coverage.
2. Keep the existing part record and companion membership metadata with defaults for old stores. Record changes by stable identity and retain the prior and resulting public attributes for affected identities. Refuse undo if a later operation changed a participant. Reversal archives new peers and keeps other work intact.
3. Use an origin-only actor action to select a bounded contribution, including explicit silence. Bind it to the intended event. Commit any consumed offers and private receiver data atomically with membership, never in the public cause, and use existing memory capabilities at read time.
4. Compare captured membership and relevant contributions at the existing short conditional write. Prepare workers before committing and publish them only on durable success. Keep later live changes across compensating dream revisions.

## Risks / Trade-offs

- Concurrent changes or an uncertain reply can otherwise leave partially applied events. Compare the observed state, use existing uncertainty handling and verify recovery by reopening.
- Unbounded event text or history copies could leak across actors. Bound declarations and contributions, expose only public attributes and use one new namespace per new identity.

## Migration Plan

Absent fields read as the existing known-role policy and ordinary active or archived membership. No startup rewrites. The person reverses an eligible event against the current membership.

## Open Questions

None.

## Operational surface

The existing Kuru session, managed project store, connector boundary and terminal own this operation on every supported binary target. It adds no bind address, listener, container, secret, external service, required tool or connection. Existing actor and part limits still apply.
