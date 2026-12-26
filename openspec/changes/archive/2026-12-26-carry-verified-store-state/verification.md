# Verification

## 1. Store invariants [critical]

- [x] 1.1 @regression (agent) Interrupt a whole-operation guard while a write receipt remains pending -> The retained receipt is reconciled and never discarded to release a later write.
- [x] 1.2 @equivalence (agent) Run existing candidate, usage ledger and ordinary publication checks -> Revision and rollback evidence stays exact.
- [x] 1.3 @integration (agent) Exercise real page, continuation and state cut reads -> Cursor scope, ordering, bounds and checked refusal still hold.
- [x] 1.4 @equivalence (agent) Exercise unchanged migration registry and history fixtures -> Digest, label, owner and prior-schema proofs still agree.

## 2. Checks

- [x] 2.1 @integration (agent) Run package, repository and Cospec checks -> Existing contracts stay pinned and all checks pass on the available host.

## Source audit

- A revision may hold a message namespace that looks like a modern file-backed mode even though the matching membership key was absent at that commit. The non-optional map lookup in `store/history/rows.rs` is therefore unsafe. A spelling alone cannot authorize a private note excerpt or reversal. A regression fixture stores such a message and compares the adjacent revisions.
- The search reader populates its layout map before looking up the exact inserted mode. Match cuts use token offsets and character boundaries. Transcript reversal records the output length immediately before appending that group. Session, state and message continuations must carry the previous row or an error.
- The usage range bound selects a byte below 255 in the original prefix and copies it through that inclusive position before adding one. Profile labels truncate sealed ASCII frames only. Provenance validates the complete mode digest before printing a prefix. Revision aliases carry their checked physical correspondence. Digest limits are enforced on bounded SQL pages before selecting complete source records.
- Pending store receipts, candidate result slots, validated ledger identities and usage pool handles are whole optional values. Exact publication remains under the existing writer and driver guards. An interrupted read-side proof must still agree with the branch, session and snapshot.

## Test-only boundary

- [x] 2.2 @integration (agent) Check `kuru-memory` without test support, then run the malformed export fixture with test support enabled -> Neither ordinary store exposes the fixture mutation. The isolated export fixture can still commit its deliberately invalid row and verify no partial destination is published.

## Historical layout regression

Before editing the reader, `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test --locked --all-features -p kuru-memory --lib -- a_mode_like_message_without_membership_remains_opaque --test-threads=1` reproduced a panic on macOS Arm64 against the isolated prepared Dolt fixture in 1.09 seconds. Storing a note under a mode-shaped legacy name without any membership record succeeded. Comparing the two admitted revisions then reached `store/history/rows.rs:33` and panicked with `no entry found for key`. The name alone is insufficient proof of the owner, layout or visibility.

## Observed results

The prepared macOS Arm64 checks shared with `retain-memory-lifecycle-proof` passed 41 focused tests and ten further cases against the same binary. They ran on `ffb38a76f` with both sets of changes applied, under the isolated test supervisor. The focused filters included `failed_database_batch_rolls_back`, `the_validation_record_receipt_reconciles`, `candidate_transition_observation`, `uncertain_committed_receipt_reconciles`, `state_read_cut_managed_paging`, `current_upgrade_migrates_usage`, `topology_state_v9_upgrade`, `conditional_state_v8_upgrade`, `changes_use_logical_addresses_through_two_layouts` and `a_mode_like_message_without_membership_remains_opaque`.

- The regression which previously panicked returned one opaque message change with no excerpt or owner. Filtering on the unproved owner returned zero changes. Both reads left the revision intact.
- Poisoned publication, lost receipts, sealed edit and selective revert, checked continuations, pinned promotion, ledger separation and restart paging all passed. No protocol or migration fixture needed regeneration.
- Production-only check, strict production Clippy with all six panic lints and package lint and typecheck passed through mise.

`mise run format:code`, `mise run cospec:managed:check` and `git diff --check` passed on the retained worktree. The scoped macOS build and supervisor checks above ran on 24 December. Build outputs from that session had been removed when work resumed on 26 December. Windows-target lint is grouped with the remaining panic audit and native Windows behavior still belongs to CI. No Windows runtime or complete workspace coverage result is implied.

On 26 December the scoped all-features macOS CLI run passed `malformed_export_fails_after_private_staging_without_publishing_a_partial_file` against the isolated prepared supervisor. The fixture alone committed the invalid row. The actual CLI reported invalid JSON, wrote no stdout or destination and left no stage behind. The same run passed the ordinary export, legacy speaker and session lifecycle controls. The earlier production-only `kuru-memory` check verified the excluded fixture build. `mise run lint:tooling` and the offline package-owned bundle verification and prefetch also passed. The local unoptimized CLI linker warned that the debug unwind section exceeded 16 MiB. The binary linked and the export assertions passed.
