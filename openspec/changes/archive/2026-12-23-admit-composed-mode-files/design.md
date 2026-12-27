# Design

## Context

Authored modes use @ names, immutable captures and a checked membership per
project. A composition still runs through the six policies. Its storage can
belong to several existing modes, with distinct histories under one session.

## Goals / Non-Goals

Make precedence inspectable, retain roles and storage across mode changes
and fail before effects on missing, incompatible or overlapping membership.
This introduces neither a new agent hierarchy nor a model-selected policy.

## Decisions

- Parse tagged file forms from the captured catalog in two passes. Resolve only
  flat member references after duplicate checks, so directory order cannot
  choose a policy. Partial members must supply every choice on their axes.
- Use the existing authored identifier for the composition. Bind a session to
  the resolver's generation, including member versions and conflict decisions.
  A changed combination cannot silently reinterpret saved state. A single
  authored mode keeps its existing launch and adoption behavior.
- Resolve retained identities against their checked owner, qualify ambiguous
  roles and keep cross-member relationships and independent parts under the
  composition. Validate stored additions as well as seeds. Never copy history
  between namespaces to simulate sharing.
- Keep writes conditional on the original checked cuts and publish all
  affected membership updates together. Dream edits stay on the candidate.
  Undo compensates the same owners and preserves later conversations.
- Put policy and storage identity beside the existing writer record. The
  session and profile select authority. A reported writer cannot expand it.

## Risks / Trade-offs

A concurrent launch or dream can change a member after it has been checked.
Guard publication with exact versions and reload only at safe boundaries.
Keep additional reads off the single-mode path. Test missing members,
cross-profile visibility, ID reuse, stale writes, undo and real terminal sizes.

## Operational surface

The existing CLI and terminal read versioned TOML inside the ordinary mode
roots. They reuse workspace trust, the native per-project memory service and
the session driver. There are no new endpoints, listeners, credentials,
external tools or architecture requirements. Each root retains the existing
file, byte and traversal limits, plus eight members per composition.

## Integration contract

Authored mode IDs use the existing @ spelling. Member choices resolve inside
the captured catalog. State keys belong to the member or the combination as
selected, and the session checkpoint records the reviewed generation. Typed
writer metadata preserves earlier single-mode decoding and participates in
the existing service surface check. Actual service fixtures and native Dolt
projects exercise these boundaries.
