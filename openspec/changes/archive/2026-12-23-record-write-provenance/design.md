# Design

## Context

Managed writes already preserve a compact receipt in the same transaction as the content. The commit message has a stable first line identifying the operation. Candidate content keeps the original commits through a proved fast-forward.

## Goals / Non-Goals

Bind a version at the granularity of the write without changing old data, adding a query to the write path or exposing a body of private reasoning. This layer supplies the evidence for later runtime and terminal changes.

## Decisions

1. Clone a view with immutable write metadata. Include the metadata on its receipt-bearing operations only. A process-wide or connection-wide current mode could cross concurrent sessions or candidate views.
2. Preserve the existing message line and append a compact, versioned record during the existing commit. The format includes a bounded list projection and an integrity check for the detail. A separate provenance table would require a migration and extra queries to join the receipt at each revision.
3. Name a writer for all writes on a call, with explicit state-key overrides for mixed calls. Validate those overrides against actual writes and retain only key digests. Include the operation ID and optional originating project digest, session and turn. Repeated copies of shared fields per row would consume the available metadata budget on larger batches.
4. List a bounded prefix in graph order. Select detail only by a canonical hash reachable from the checked view. Optional membership comes from that exact commit. Never recover part wording from the current profile.

## Risks / Trade-offs

- [Oversized or malformed metadata] → Validate size, selected keys and identifiers before mutation. Check stored length and detail integrity, exercise a large round trip with the bundled engine and reject incomplete detail.
- [User content mimics a trailer] → Keep annotation separate from user values, require a complete receipt line, delimiters and validated typed data. Test injection attempts in labels and bodies.
- [A lost reply gets the wrong writer] → Cover metadata in the receipt fingerprint with a distinct encoding while preserving unannotated receipt bytes.

## Operational surface

Managed clients and owners must agree on the private protocol. Refresh the checked-in surface from current samples with the recording variable enabled only for regeneration. Recheck without it. Use the pinned bundled Dolt, isolated driver sessions, recovery and backup fixtures, including read-only opens. Existing storage formats and historical commits remain readable.

## Integration contract

The memory package owns the managed service and checked request dispatch. The authenticated client attaches optional structured writer data to a receipt-bearing view mutation. The service validates IDs and digests, selects the exact branch and binds the resulting data to the existing UUID receipt. The generated protocol fixture covers every writer and inspection variant. No caller gains raw SQL access or provides a query. Dolt receives a bound message during the existing commit and serves a bounded projection from its log.
