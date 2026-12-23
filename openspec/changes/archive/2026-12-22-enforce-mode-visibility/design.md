# Design

## Context

The mode contract already selects mandatory and optional sources and validates its references. The actor currently receives a broad memory handle and separately checks a string namespace. Peer mail, consultation responses and speaking contributions take different paths. Existing project and session checks on the private service remain authoritative.

## Goals / Non-Goals

The visibility spec defines the behavioral boundary. Keep data-driven decisions pure, make them reusable by authored modes, and leave human inspection, shell permissions, profiling, speaker selection and layout migration in their existing owners. Shared stores here are exercised through test-only declarations.

## Operational surface

The existing local terminal and headless turn record can display withholding metadata. No new bind address, container, credential, listener or deployment path is involved. Verify the test-only profile through a recorded runtime turn and a completed terminal frame, and exercise the shipped reference surface in a real PTY. Native runner coverage remains distinct from local cross-target lint.

## Decisions

- Resolve a validated declaration against a single recorded session turn count per request. Keep typed phases and mandatory explicit input. A callback into live storage during assembly would produce inconsistent grants under concurrent writes.
- Give actor work a checked projection of its selected memory view. Only the profile can construct the opaque capability, which binds namespace, owner, recorded session, view and sources. An untrusted namespace string alone cannot select another part's records. Existing owner RPC operations still check their own origin and session constraints. A second authorization protocol inside Dolt would duplicate the trusted harness boundary.
- Treat shared stores as separately named resources with explicit read and write membership. Reusing an actor's private location would violate identity isolation. A private write still records the actor's current work when earlier history is withheld.
- Derive roster, relationship filtering, resolution, attribution and refusals from the same knowledge decision. A denied edge and an unknown sender have different purposes. Preserve the actual sender for human activity while restricting the actor's projection.
- Publish only bounded withholding reasons through the existing event path. Adding an explanatory prompt would disclose the restriction to the part.

## Risks / Trade-offs

- Prior delivery remains visible in the recipient's own history. Withdrawal governs future reads and deliveries and does not erase memories.
- An indirect path could restore a marker. Exercise recorded prompts, estimates, consultation, ordinary and automatic and manual compaction, private history and published summaries.
- The service and human inspector retain storage-level access. Restrict capabilities to part operations and document this boundary without implying a separate database sandbox.
- Avoid extra database reads on the reference path by using the runtime's captured session state. Compare all four reference goldens before and after the change.
