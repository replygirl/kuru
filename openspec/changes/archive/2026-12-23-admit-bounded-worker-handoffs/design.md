# Design

## Context

The request wave already has current admission evidence, checked tool offers, a charged tool count and the active hook budget. Provider completion uses a shared observer for usage settlement and an attempt boundary immediately before each native send.

## Goals / Non-Goals

Reserve work in proposal order and settle it inside the requesting turn. A worker has no roster, speaking policy, standing memory, personal grant, background lifetime or role in future turns. This increment runs an inference-only first level. Worker tools and nesting will use the same admission and records separately.

## Decisions

- Keep the delegation tool in runtime dispatch. A generic connector would not own the shared budget, model selection or task lifetime.
- Count a start exactly once and bound each mixed destination by the ceiling of its weighted share. Independent fresh budgets would allow overspending. Floor division would prevent either destination at a cap of one.
- Give every worker its own invocation identity in the ledger under the existing part. A separate actor would pollute the part fold. Count attempts at the call immediately before sending because a permission or destination check can run more than once.
- Use a private transcript writer with an explicit outcome. Returning the intermediate exchanges to the parent would leak the worker's process. A cancelled or stale write is never grounds for retry.
- Preserve the existing permission selector and approval interface. Separate worker authority from the later tools it might use. No grant silently carries permission for a different selector.

## Risks / Trade-offs

- [Waiting with one provider permit] → Release the actor permit before dispatch and acquire cancellably for the worker.
- [A model never returns a usable reply] → Bound the number of provider attempts including empty continuations. Preserve incomplete and refused outcomes.
- [Secret context crosses the boundary] → Build a fresh request from the brief, pinned route and applicable checked instructions. Project only bounded results and numeric activity.
- [Compatibility] → Preserve built-in declarations and journal replay. Pin the additional usage phase in the private protocol.

## Operational surface

No new processes, external services, cloud accounts or system settings. Executing the new tool requires a mode that selects it, a verified provider and the normal permission decision.

## Integration contract

The originating provider route, model, price, invocation and context budget follow the admitted proposal. Memory reuses the session's checked driver and private transcript writer. The ledger records a worker phase, including measured transport retries. The terminal and noninteractive consumers see bounded attribution and limits.

## Interaction

A terminal permission request identifies delegation and displays the checked, redacted brief. Only the existing approval answers apply. In headless use, absent authority produces the existing structured refusal. A budget notice states why work stopped without printing the private transcript.

## Behavioral evaluation

Use fixed providers to compare the request history, permission outcomes, turn tool count and ledger across peer-only, worker-only and weighted modes. Verify exact retries with a local transport fixture and verify the existing mode dispatch baselines separately.
