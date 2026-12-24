# Design

## Context

The private memory service serializes mutations, binds each to its request proof and reconciles lost replies. Real Dolt stores stable note sequences, session and summary evidence, stored layouts and existing operation metadata. Human correction and forget are distinct actions.

## Goals / Non-Goals

Provide metadata-only origin lookup and one explicit project-note revert through the CLI and reusable runtime APIs. Preserve old and imported data, archived parts and the checked main history. Exclude candidate publication, membership rollback, unrelated stores, automatic consolidation, authoring new wording and actor access to operator evidence.

## Decisions

- Verify revision reachability and the recorded location on each side. Resolve the chosen address before reading history. Follow actual row changes in graph order. Ignore namespace-only moves and merge copies. A note can have both an introduction and a more recent write. A summary's immutable producer metadata names its turn or standalone operation.
- Restrict restoration to the exact earlier main cut and one part represented at both cuts. Use the recorded layout independently of today's declaration. Check retained ownership, storage role and supported record codec and validate the runtime's part policy. Keep both membership and summaries outside the write.
- Produce a complete bounded preview from the two immutable cuts. Bind confirmation to the exact store, owner, target and current head. Changed wording is reversible one row at a time. Restoring an absent record or forgetting a later record requires its explicit stable sequence. Reject mismatched, duplicate, incomplete or empty action sets.
- Recompute the plan in the owner before mutation. Under its serialized transaction require the same main head. Preserve original sequences, roles, encodings and session attribution. Reuse selected note deletion. Resolve the resulting child commit by its receipt even if another session subsequently writes.

## Risks / Trade-offs

A revert can unintentionally erase new work or revive sensitive information. Require an exact preview with no hidden changes and describe current removal and retained history in both directions. Refuse a stale view, collision, malformed record or uncertain outcome. Keep unbounded history scans out of ordinary turns and new actor context. A historical lookup may inspect changed rows, but only small metadata is returned.

## Operational surface

Expose origin and preview as provider-free reads requiring an existing project. Only explicit confirmation needs the private writer. Keep controls separate from candidate transitions, identity scope changes and actor permissions. Test real CLI invocations, managed clients, independent read-only opens, concurrent writes and response uncertainty. Document syntax, defaults, history retention and limits.

## Integration contract

The memory package owns typed authenticated view requests, replies and refusals. Record the new minor in the compiled protocol pin, rerun without recording and preserve exact request settlement. Use the pinned bundled Dolt and its read-only role to verify history traversal and receipt selection, including remapped layouts. No new SQL table, index, dependency or provider call.
