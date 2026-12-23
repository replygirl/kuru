# Verification

## 1. Private records after interruption [critical]

- [x] 1.1 @runtime (agent) Interrupt a gated wave with a queued serial call -> `tests::batch_outcomes::interrupted_batch_keeps_write_and_read_results_private_and_marks_the_rest` passed against the embedded engine. Later context kept one actual read, a cancellation and an unstarted call. The public transcript, peers and another session received no receipts.
- [x] 1.2 @runtime (agent) Interrupt a completed write and lose a private checkpoint reply -> the same test found the exact applied checkpoint in later context. `losing_a_confirmed_receipt_reply_does_not_duplicate_or_replay_it` passed against the managed service. The original read appeared once, the next serial note stayed absent, a proven note write reconciled once and a rejected write retained its error.
- [x] 1.3 @runtime (agent) Interrupt native shell and MCP dispatch -> macOS `cancelled_shell_turn_reaps_the_observed_owned_process_without_replay` and `cancelled_http_mcp_mutation_is_received_once_and_session_is_closed` passed. Both classified the effect as unknown, closed owned work and refused replay.

## 2. Independent cancellation [critical]

- [x] 2.1 @eval (agent) Stop one gated read, then release its sibling -> `stopping_one_read_preserves_siblings_and_ordered_continuation` emitted the second cancellation first and delivered both original IDs and outcomes in proposal order. `tool_cards_keep_exact_admission_order_and_reverse_settlement_identity` rejected a stale stop after call ID reuse.
- [x] 2.2 @regression (agent) Exercise ordered post-hooks, peer consultation and cognitive cancellation -> the focused runtime rerun passed all eight matching tests, including the post-hook timing and peer consultation regressions found in the broad suite. The three focused connector checks passed for read admission, edit conflict and shell timeout.

## 3. Per-call reporting [critical]

- [x] 3.1 @e2e (agent) Drive real PTY frames -> macOS `real_pty_batch_wave_keeps_completed_read_on_turn_and_member_cancellation` passed. Escape at 80 columns and F6 then F8 at 120 preserved a completed file read and a cancelled fetch. Only the latter continued. The expanded shell preview at both widths showed unknown status and redacted output.
- [x] 3.2 @integration (agent) Check JSON interruption, output and redaction -> `headless_held_output_broken_pipe_and_exit_dream_preserve_completed_retry` passed with a real SIGINT. The interrupted report showed ok, unknown and not_started, excluded private results and preserved exit 130. The existing HTTP stream and Unix shell continuation checks passed.
- [~] 3.3 @e2e (agent) Run native fixtures on other supported hosts -> defer: Linux and Windows behavior requires native CI. This host is macOS. Windows target lint passed and provides compile evidence only.

## 4. Repository checks

- [x] 4.1 @integration (agent) Run package checks and documentation validation -> The complete macOS runtime suite passed 276 tests. After capping the private history lookup at the store limit, all six focused context and batch checks passed, including the maximum 1,024-call configuration. Focused connector, terminal, JSON and shell fixtures passed. Host and Windows-target package lint, runtime typecheck, format:check, docs:check (build, links and content), cospec:managed:check and git diff --check passed. Workspace coverage and native Linux and Windows runs remain CI work. No live account or provider was used.
