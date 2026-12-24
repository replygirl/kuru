# Verification

## 1. Turn coordination [critical]

- [x] 1.1 @e2e (agent) hold a real turn open, submit from two clients and release the first turn -> control_running_input_and_two_writers_share_one_admission_order passed against native host and relay processes. Both clients observed the same order and terminal answers. The exported transcript contained one correction and three answers in order.
- [x] 1.2 @e2e (agent) cancel a named turn with prompts from two clients and then cancel the old turn again -> control_return_and_cancel_are_bound_to_each_client_and_exact_turn passed with a held pre-turn hook. Each client recovered only its own IDs. An old cancellation left the successor intact and the export contained one interruption.
- [x] 1.3 @integration (agent) detach or revoke an authorized client during work -> control_reconnect_and_last_disconnect_leave_admitted_work_owned and queued_ids_stay_owned_and_slow_readers_cannot_lose_returns passed. Withdrawing drive returned just the affected drafts. The session reopened with the admitted answer after the last client left.
- [x] 1.4 @runtime (agent) add and withdraw input, expire a waiting ticket and fill the queue -> The runtime queue suite exercised a checked input ticket, command rejection, an expired boundary, 64 waiting entries and full return capacity. Both queue cases and the real running-input case passed.
- [x] 1.5 @integration (agent) attempt self-delegation or reuse a disconnected identity -> Observer self-grant, expired identity and cancellation after drive revocation were rejected. The reattached client had a distinct ID and no drive access.

## 2. Compatibility

- [x] 2.1 @equivalence (agent) exercise focused terminal, observer and CLI regressions and host and Windows checks -> Eight runtime cases and 26 applicable terminal, queue, visual and client cases passed. The dedicated child fixture is ignored as a standalone test by design. Host and Windows-target lint, repository checks, formatting and documentation passed. Native Windows and Linux execution belongs to PR CI.
