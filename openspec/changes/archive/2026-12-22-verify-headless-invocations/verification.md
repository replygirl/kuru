# Verification

## 1. Headless output and retry [critical]

- [x] 1.1 @e2e (agent) Run the real binary with each of three input sources and output forms against a loopback endpoint -> The macOS terminal fixture headless_input_output_matrix_and_exact_retries passed all nine cells. It matched original user bytes at the loopback endpoint, parsed typed final JSON and versioned stream frames, checked plain text, accepted only fixed startup notices on successful stderr and excluded private markers on both streams.
- [x] 1.2 @e2e (agent) Retry completed IDs with resume and continue across output forms and change one input -> The same binary fixture recovered each completed ID through --continue and --resume, including across formats. A changed pipe received a rejected terminal and exit 2. Neither the request counter nor the replacement file marker changed.
- [x] 1.3 @e2e (agent) Refuse retry after a possibly dispatched unfinished turn -> headless_denial_is_nonfatal_and_failed_dispatch_refuses_replay passed. Failure after the real write and exact retry both exited 1. Retry reported prior external work, preserved the marker and made zero further requests.

- [x] 1.4 @regression (agent) Count model listings as well as inference on a resumed explicit ID, with normal exit dreaming enabled -> Before the fix the macOS loopback counts rose from 11 to 12 after completion and 13 to 14 after refusal. With the claim-bound journal check, both tests passed with no new requests, including with normal exit dreaming on completed retry. A fresh explicit ID in the same session listed models and wrote the file.

- [x] 1.5 @integration (agent) Repeat a completed request after removing its fixture key -> A missing fixture API key refused a stored answer with status 1 and empty stdout. The isolated replacement_login_rejects_old_provider_before_sending_pending_context connector fixture checked both same-account and different-account replacement without additional sends. Runtime checks also rejected an unrelated session and a targeted request.

## 2. Rejection and delivery [critical]

- [x] 2.1 @regression (agent) Exercise real invalid or conflicting input and selection flags before authority -> On the unmodified macOS binary, --resume test run prompt --continue created memory and exited 1. Two whitespace-only sources created memory and exited 0. After the guards, all invalid inputs, conflicting flags on either side of run and invalid ID cases returned exactly 2 before data creation or endpoint use.
- [x] 2.2 @e2e (agent) Exercise overall trust refusal, denied tool, provider failure, controlled cancellation and broken output -> Native macOS pipe and PTY fixtures passed. They observed 3 before contact on untrusted configuration, 0 with a tool permission denial returned to the provider, 1 after a failed follow-up, 130 on held stdin, setup, output and exit-dream interruption, and 141 for a closed output pipe. Completed retries retained the journal.
- [~] 2.3 @regression (agent) Interrupt the retained child in its own Windows process group after actual dispatch -> defer: Native Windows execution requires the Windows CI host. The private group case targets only the retained child after a file write. No broadcast Ctrl+C or live provider was used here.

- [x] 2.4 @regression (agent) Try multibyte 128- and 129-byte IDs, blank and control IDs, and a synthetic completed legacy journal -> An isolated 129-byte ID reached a deliberately invalid config and returned 1 before the fix. It returned 2 with the ID error and no data directory afterward. The real binary matrix reused an exact 128-byte Unicode ID and refused oversized, blank and control IDs. The storage tests proved distinct spaced and unspaced IDs. The runtime recovered a synthetic pre-v7 completed journal under its original longer ID with zero provider work and refused a new turn under it.

## 3. Delivery

- [x] 3.1 @integration (agent) Validate the command reference, changed Rust targets and repository checks -> 29 scoped macOS tests passed across the TUI library (8), CLI (4), terminal and binary (7), runtime (5), memory (2) and connector identity paths (3). Host Clippy, Windows-target Clippy, typecheck, format:check and lint:tooling passed for the affected work. docs:check built the public reference and checked links, anchors and artifacts. No live account was used.
- [~] 3.2 @e2e (agent) Exercise remaining native jobs and workspace coverage -> defer: Native Linux and Windows execution and combined instrumented workspace coverage belong to CI. The macOS branch ran scoped native checks and retained the existing gate.
