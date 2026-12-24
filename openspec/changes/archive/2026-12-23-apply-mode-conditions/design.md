# Design

## Context

Every provider request has an actor, a phase and an existing grant. A condition belongs to the pool. It has no identity, actor mailbox, permission or private history.

## Goals / Non-Goals

**Goals**

Apply one reproducible condition snapshot to all live peer requests in a turn. Support project-wide or session-local condition choices, distinguish signal data from the mode's interpretation, and let the person inspect changes while keeping hidden metadata out of requests.

**Non-Goals**

No clinical inference, imported sensor inputs, new built-in interpretations, changes to project trust, extra model calls, or changes to dream and compaction policies. Layout, development and state-dependent recall are distinct choices.

## Decisions

1. Use pure checked core decisions. Names, values, ranges, zone boundaries and declared effects are bounded. A zone only reduces the existing participation plan and tool sets. Shared restrictions cannot give one actor exclusive authority.
2. Only explicit local input supplies a signal besides declared ambient values. Record the raw input, source, estimate, confidence, resulting zone and rule. The person selects among authored frame alternatives. Accompany the original request with the declared cue. Never rewrite messages or append undisclosed frame labels.
3. Keep signal and frame choices under a mode-specific key with the declared scope. Conditional replacement prevents competing sessions from silently overwriting one another. Use the checked committed snapshot on the next turn. The default profile makes no extra store read.
4. Use completed turns as the recorded clock for rise, recovery and held-back accumulation. The tick never waits on wall time. Store only bounded per-unit state on successful settlement, keep the turn's report unchanged, and unlock a held level only on a new instance of the declared event.

## Risks / Trade-offs

- A provider can invent a missing tool. Check the offer both when building requests and before dispatch, including workspace and peer work. Keep normal permissions and budgets.
- Untrusted or stale state might no longer match a declaration. Reject mismatches before dispatch, bound all decoded metadata and keep replay observational.
- Concurrent changes could split a turn across two zones. Use the same admitted snapshot through every round, with committed changes visible on the next admission.

## Migration Plan

Missing statements and missing pacing data keep existing behavior. No startup rewrite or schema migration is required. A session without a shared condition reads no other session's state.

## Open Questions

None.

## Operational surface

The existing local terminal accepts explicit idle input and reports modeled state. No listener, sensor, network endpoint, new secret, background process or platform dependency is added. The normal session driver and bounded actor pool remain responsible for dispatch.
