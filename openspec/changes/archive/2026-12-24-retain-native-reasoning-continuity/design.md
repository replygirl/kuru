# Design

## Context

The native connector holds immediate tool continuations while the runtime persists typed actor messages, actual receipts and readable reasoning summaries. Ordinary requests already select a bounded, session-specific suffix after the current compaction cursor. A durable native continuation belongs exactly where those boundaries meet.

## Goals / Non-Goals

Restore each eligible producer's own reasoning in later requests on both OpenAI routes. Keep native values opaque. No new summary source, display surface, auth store, global conversation cache, expiry, cross-session transport or broader retry authority.

## Decisions

- Attach one nullable private field to the assistant row through the ordered memory migration. The row provides its history address and sequence. Keep the turn, invocation, connector identity, item order and only the fields needed to reconstruct a supported group. A second journal or generic state payload would complicate atomicity and expose bytes through ordinary exports.
- Use the existing checked writer and session claim, attribution, transaction and receipt. Append the assistant row, any marker and the existing readable summary batch together before tool dispatch. Seal the new field at the assigned sequence. Leave old rows untouched.
- Reuse the current history selection. The eligible path reads bounded private records at the same database revision and follows exact summary references in a batch. A separate post-read of mutable history could splice different revisions. The ordinary reader, compactor, public transcript, worker, dream and unsupported providers need no private payload.
- Give the connector opaque context through the actor's existing accounting observer. Keep private bytes out of content blocks, provider events, diagnostics and generic requests. Verify scope, route, account, model and whole admitted companions before reconstructing the ordered provider items. Use only final native output and the actual settlements. Historical prose never authorises calls.
- Preserve ordinary preflight and mandatory pending input. Select optional complete groups against the remaining request limits, measure actual payload and report counts. On a definite item rejection before output, retry once from the plain projection under the same attempt controls and issue a generic notice. Preserve all live calls and receipts. An uncertain request remains uncertain.
- The OpenAI [reasoning guide](https://developers.openai.com/api/docs/guides/reasoning) describes carrying encrypted reasoning with stateless requests. Keep the subscription and API-key auth paths independent and exercise each with isolated native fixtures.

## Risks / Trade-offs

- [Changed or withheld history] → Recheck grant, owner and complete native group against the admitted suffix. Skip mismatches without discarding stored work.
- [Private metadata in diagnostics] → Use bounded, redacted records and fixed failure categories. Probe public surfaces, provider error bodies, terminal frames and exports with sentinels.
- [Oversized payload] → Bound each record and the cumulative read. Include whole groups only under final transport and context limits. Preserve current receipts even when history must shrink.
- [Migration and restore] → Verify old rows and backups, field identity under storage conversion, absence from export and explicit purge.

## Operational surface

The private wire advances for checked storage operations. Older stores upgrade through existing ordered migrations. Use a retained pre-upgrade backup when running an older binary, since older readers refuse an unknown schema.

## Integration contract

Only Kuru's native OpenAI connector interprets the private value. Memory handles bounded opaque data at the existing project, producer and session boundary. Route identity retains no credential or raw endpoint. Local and managed operation validation agree before applying a write.

## Interaction

Use existing context accounting for omitted groups and the existing local notice path when a provider refuses one. The person can continue without inspecting provider data or approving another tool call.

## Behavioral evaluation

Use typed local fixture providers, isolated CLI processes, a native terminal, managed memory, account and model changes, hidden-history requests, compaction and exact retry. Check the provider request body as well as public absence. Verify migration, old and new backups, sealing conversion, purge, the private wire pin and current user documentation.
