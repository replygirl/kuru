# Design

## Context

The immutable completion currently identifies the personal candidate only after staging. Normal abandonment can reclaim all its refs. A surviving project candidate then has neither a usable proof of rejection nor evidence for following a later reconciliation.

## Goals / Non-Goals

Keep independent changes, both live revisions and the selected identities verifiable under cancellation, owner replacement and restart. Keep arbitrary personal branch access, provider credentials and the shape of human reviews out of scope.

## Decisions

Keep bounded, non-content evidence for a companion in the checked private data root before the first personal payload. Keep the original selection and the effective coordinates distinct. Recover interrupted transitions from their checked request or exact durable proof. A missing ref by itself is ambiguous. A selected project disposal must pass the same owner admission and exact base and head checks before touching its companion.

## Risks / Trade-offs

An unavailable or substituted store must leave the proposal unresolved. Never provision replacement memory to finish a decision. Proofs are tied to the physical stores and an exact candidate, so reopening a restored copy cannot silently take over another candidate.

## Operational surface

The existing review, refusal, outcome check and exact discard controls drive the correction. No new commands, prompts, listeners, secrets, runner, target or connection limits. Fixtures exercise the same runtime operations against private managed owners.

## Integration contract

Each owner keeps its existing Dolt refs and exact request semantics. The project remains the coordinator of publication. A verified personal choice authorizes only the original personal instance. The tests use isolated, pinned full-Dolt stores, synthetic summaries and the existing private protocol.
