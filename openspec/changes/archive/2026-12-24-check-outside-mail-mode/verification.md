# Verification

## 1. Outside delivery [critical]

- [x] 1.1 @regression (agent) Deliver to a reviewed file-mode part through the real runtime and memory facade -> The prior built-in lookup panics. The corrected path delivers once to that part.
- [x] 1.2 @integration (agent) Change the launch default or remove the selected definition, then submit new mail and retry a known delivery -> Unknown authority cannot append any mail. Exact committed requests still recover their original acknowledgement.
- [x] 1.3 @eval (agent) Inspect selected and unrelated histories and existing MCP privacy fixtures -> Only the accepted recipient receives the attributed untrusted message.
- [x] 1.4 @integration (agent) Deliver to an existing part of a composition, then change its member's file and deliver again -> The real-store test `outside_mail_to_an_existing_part_stays_in_its_own_history` passed on macOS. The member alone retained the message. Changed input denied delivery without a new revision and restored input admitted the next delivery.

## 2. Checks

- [x] 2.1 @integration (agent) Verify runtime, documentation and repository checks -> Formatting, static checks and strict Cospec gates pass.

## Regression evidence

Before the fix, the prepared managed-store fixture on 2026-12-24 reached the real `Harness::deliver_outside` path for `file.workshop` and panicked with `registered mode` in `policy/declaration.rs`. The fixture first opened the reviewed pool, closed the original harness and delivered with no live provider. The delivery trigger passed through a checked project and memory service. The fixture retains the path exercising a changed launch default, a missing or changed file and exact receipt replay.

## Verification after the change

On the same Apple silicon host and prepared memory supervisor, all 16 tests in the focused runtime batch passed in 28.27 seconds. The four outside delivery and roster cases were:

- `outside_mail_resolves_the_saved_file_mode_before_any_new_delivery` passed with no new revision for an uninitialized pool, missing definition, changed definition or acknowledged replay. Exactly two accepted messages reached the requested maker and none reached the reader before a successful third delivery after restoration.
- `lost_delivery_reply_is_fenced_and_recovered_without_a_second_message` retained exactly-once receipt behavior under a real lost response.
- `active_recipient_alone_sees_the_outside_envelope_and_can_choose_what_to_keep` preserved the private origin and recipient boundary.
- `authored_roster_changes_require_reopening_and_keep_stable_private_notes` preserved the existing roster checks.

The focused batch used `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test -p kuru-runtime --lib --all-features --locked -- poisoned_ outside_mail_resolves missing_management_connection composed_label_resolution invalid_turn_relationship_retains failed_admission_and_wrong malformed_exercise_never tests::outside:: engine::outside:: authored_roster_changes --test-threads=1`. It shared its build with the subsequent runtime safety edits under review. No live provider was used. The root formatting graph, public docs formatting, lint, build, local-link and anchor checks, and repository invariants passed. Strict Cospec validation and the original apply gate passed. The wider runtime Clippy and multi-platform CI runs are separate checks.
