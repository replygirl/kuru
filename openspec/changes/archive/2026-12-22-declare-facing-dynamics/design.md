# Design

## Context

A single invocation can select more than one speaker. Each dispatched choice already passes through a checked policy decision, a speaker hook and a journal event. The work and visibility policies independently limit tools and inputs.

## Goals / Non-Goals

**Goals** include an independent eligibility declaration, three selectable dynamics and an extension path, a checked fallback and bounded evidence on every dispatch. **Non-Goals** include new modes, provider work, new role authority or storage migrations.

## Decisions

Use one current roster plus evidence of actual draft requests and successful contributions. A direct flow has no required drafts. A designation may name a seed or role, with replacements validated against that same roster. Continuity may influence a fresh measured choice only. Read the prior completed speaker from session state. Reusing this state avoids a second counter that could drift on failure.

Keep choice and admission separate. The runtime checks identities, admissible directions, eligibility and any required contribution. No dynamic changes context, tool policy or hook authority. Register work statements with the same reader so a direct flow can be selected independently. Reuse the existing event's detail for public selection metadata and local evidence. A completed record uses its own last dispatched choice even after coalescing or exact retry.

## Risks / Trade-offs

Older journals lack selection metadata. Show an unrecorded choice without reconstructing the reason from text. A custom rule could leak private content through its reason. Only declared public identifiers pass the headless projection. A failed draft can be mistaken for an unrequested one. Track the actual calls and test both outcomes.

## Operational surface

The existing terminal and Run writer display the decision. The same bounded JSONL queue, platform lifetimes and final delivery apply. No new socket, process, credential, build tool or deployment is required. Binary checks use local fixtures and isolated state.

## Integration contract

Keep the v1 public stream's five record kinds. Append an optional object to a selecting status or a completed terminal record. Use identifier strings for speaker, dynamic and rule and an optional fallback. Keep the saved event's outer fields unchanged. Decode plain reason details and prior measurements without treating them as declared metadata.
