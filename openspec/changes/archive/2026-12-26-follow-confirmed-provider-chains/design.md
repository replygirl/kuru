# Design

## Context

Each part resolves its model and provider at dispatch. A connection can move between explicit keys. Only the adapter knows when an HTTP rejection remains eligible after exhausting those retries. The actor prepares context, persists local inputs and records an invocation even if inference later fails.

## Goals / Non-Goals

Limit extra work to a matching opt-in chain. Preserve independently reviewed projects, session commitments, per-part grants, native tool identity and the existing direct path. No pooled subscriptions, implicit alternative, inferred payer, new approval record or additional retry class.

## Decisions

- Match the first entry to the actor's current selection. An unconditional first entry could silently replace a saved model or a managed part setting. An exact model gate keeps unrelated actors out of the chain.
- Let the runtime rebuild a selected invocation after the connector supplies typed rejection evidence. An HTTP proxy could forward the wrong private context, prices, tools or model assumptions. Each new route passes managed selection checks and the existing local destination review.
- Use an operation-scoped actor choice and a shared send counter for one logical request. A permanent redirect would affect later turns. Multiplying separate provider and key ceilings would allow unbounded growth as more alternatives are configured.
- Retain each input once. Check the committed actor suffix before rebuilding a request so that pre-existing private history and required current inputs stay distinct. Carry ordinary context through the existing projection. A copied wire payload would bypass the new provider's boundary.
- Project moves through Kuru events with checked names and fixed rejection categories. A system prompt announcement would change actor behavior and waste tokens.

## Risks / Trade-offs

- [Credential crossover] → Validate the literal route and the trusted endpoint expansion. Never infer eligibility from provider text or an error substring.
- [Replay after acceptance] → Only a typed exhausted pre-acceptance rejection can authorize movement. Keep tool continuation and historical-recovery restrictions in force.
- [Diverging memory and usage] → Settle one provider before admitting another and retain the operation ID with distinct invocation IDs. Check actual private rows and usage after real requests.
- [Extra latency] → Keep unused alternatives dormant. Approval, catalog lookup and context sizing occur only on a selected service.

## Integration contract

Keep the current credential, invocation and event interfaces. Use typed request-attempt callbacks and existing project destination approval. Exercise native subscription and API protocols with isolated local issuers, synthetic credentials and real ledger reads.

## Operational surface

No new listener or background service. The foreground terminal owns local reviews. The ordinary command, structured output and cost views report results. Existing approved provider sections work independently when the chain is absent.
