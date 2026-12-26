# Design

## Context

Dolt's commits retain content and parent hashes. Updating current rows or copying engine chunks into a second location leaves readable historical payloads. Existing state, summary rows, candidate tickets and receipts already refer to stable revisions or the original physical owner.

## Goals / Non-Goals

Provide the checked construction step for an exclusive stopped-store conversion. Leave key presentation, crash recovery around directory moves and user command activation to the publication step. Keep ordinary opens free of conversion queries.

## Decisions

- Rebuild in a fresh engine under an authenticated store key. Read immutable source commits in parent order, apply the compiled table definitions and transfer bounded row changes under the owner's existing field addresses. Executing source-supplied schema text would cross a trust boundary. A plaintext clone would violate the image contract.
- Retain a one-to-one mapping of old and new native revision names inside a checked native ref. Bind its exact head to the protected identity. Translate at typed revision boundaries, keeping normal reachability checks. Blind replacements inside arbitrary serialized state could change user content and break exact request proofs.
- Preserve the original physical owner identity during exclusive replacement. Bind a fresh protected SQL origin in the replacement, retain the original historical scope, and use the existing fresh authority on restore. A new owner identity at conversion would invalidate outstanding logical receipts.
- Separately sealed equal values can produce a false native merge conflict. In an unpublished replay of an already accepted merge, inspect both full rows through their checked field addresses. Take the first parent's representation only if the entire logical rows match. Keep the ordinary candidate conflict path independent.
- Verify replayed rows, graph and native branch state before allowing a completed stage. Refuse dirty or unfamiliar records and retain the original. Accepting a partial list would silently omit history.

## Risks / Trade-offs

[Long histories] → Transfer changed rows incrementally, preserving source order and avoiding per-commit copies of the entire database. Measure actual bundled-engine behavior.
[Partial SQL application] → Treat the whole unpublished stage as unfit on a failed or uncertain step and avoid replay into it.
[Changed migration and usage metadata] → Rebind provenance and strict engine proofs in the target representation. Independently inspect a native backup and test exact request recovery.

## Integration contract

The memory owner supplies the source server, new private destination and verified directory key. The bundled engine fixture uses two independent directories and checked SQL connections, a synthetic key provider, and real candidate, usage and backup operations. Old external hashes remain typed revision names. Native SQL references use their verified replacement hashes. Each release's schema changes are taken from the existing migration registry, keeping the current private wire and live schema unchanged.
