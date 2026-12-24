# Design

## Context

A part's serialized fields already feed both the seed pins and a relationship's provider-visible member list. The declaration reader records choices and defaults, while some default wording is assembled at runtime.

## Goals / Non-Goals

Produce a deterministic identity with explicit ownership of the two generations. Preserve every existing request and avoid runtime access to source files, repositories, memory or provider state.

## Decisions

1. Core hashes canonical structured values under a format tag. Include the complete inspection account, effective role seeds and settings, effective dream plan and policy revisions. A hand-picked subset of declaration keys would miss future axes. A version field on Part would change relationship prompts.
2. The expected SHA-256 of each named compiled policy's behavior fixture serves as that policy's revision. A test recomputes the map from checked decisions. A manually bumped integer could stay unchanged when a golden changes. Hashing source files would also version comments and formatting.
3. Runtime renders shared templates with fixed placeholders once to derive its common digest. The real builder uses the same constants and functions. Hashing a real request would capture changing project and conversation data.

## Risks / Trade-offs

- [Behavior probes are finite] → Keep the existing behavior suite and add representative, deterministic outputs per policy. Pin the full revision table and exercise a changed decision.
- [Project content influencing generation] → Compare requests from distinct project instructions with the same profile, including their prefix boundaries.
- [Label mistaken for authority] → Bound display text at declaration resolution and always expose it with both digests.

## Operational surface

This changes request assembly. Observe request bytes and roles with the existing deterministic provider fixture and isolated managed memory. No user accounts or network access are involved.
