# Design

## Context

The opening happens after pre-turn hooks have supplied the effective request. The runtime owns the admitted set, condition limits and current turn state. A completed session checkpoint already records which actors missed deliberation.

## Goals / Non-Goals

Enable the approved common mappings without a new provider call, session service, message store or mode-name check. The shipped mappings, exercises and relationship actions are separate changes.

## Decisions

- Resolve a bounded list of literal request cues and stable identity preferences in core. An extra classification request would spend budget before the peers can act and would receive a copy of the request. A cue can only rank existing candidates or select a checked direct route.
- Record waiting identities at the existing completion boundary from successful preservation of leftover mail. A per-actor history scan on each turn would read private records and add store work to ordinary startup. This hint cannot open any source and expires after selection or loss of eligibility.
- Use the existing current turn evidence and tie policy for ranking. Under `target_then_bids` the previous speaker can continue only within a declared margin and on its own positive bid. Ties and missing bids give it no priority. Clipping or replacing observed scores would make notices unreliable.
- Add an identity-specific register after the shared instruction prefix on ordinary requests. Rewriting stored seeds would need a migration and alter the approved identities.

## Risks / Trade-offs

- A literal cue can also occur in a quotation. It can narrow invitations but cannot change permissions, budgets or credentials.
- A profile may name a later retired participant. The runtime still intersects with live availability and eligibility. Forked sessions have no inherited waiting preference.
- A late tool result can change who has the best evidence. The optional before-text rule permits a handoff only while no reply has begun.
