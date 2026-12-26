# Verification

## 1. Checked values and effects

- [x] 1.1 @equivalence (agent) Re-run existing request, permission, file and shell fixtures -> Request selection, tool state, cleanup and receipt contents match.
- [x] 1.2 @integration (agent) Exercise account isolation and protocol errors against private loopback fixtures -> Only the bound source is used and secrets remain private.
- [x] 1.3 @unit (agent) Exercise malformed transitions and stream boundaries -> No effect from an invalid approval or unverified input, and no unredacted release.

## 2. Product contracts

- [x] 2.1 @eval (agent) Compare existing agent-facing result projections -> Keep the selected fields and clipping behavior.
- [x] 2.2 @integration (agent) Check host and target-specific code and repository policy -> Package static and Cospec checks pass.

## Source audit

- Responses checks input boundaries before subtracting a message count. A receipt must match a pending call and duplicate receipts fail. Matching cardinality then proves every lookup before constructing the wire input. The shared prefix is validated against the actual instruction length and character boundaries. Subscription identity stays internal to its checked login. No new debug, serialization or credential surface is required.
- MCP challenges advance over bounded ASCII punctuation and quoted bytes. Unquoted text ends only at an ASCII delimiter or the end. Enum names require the same array length as the declared variants. LSP, OAuth, model streams and hook transfers advance using the bytes just written or read. Result previews cut on UTF-8 boundaries, preserving complete redaction markers.
- File paging rejects zero offsets before conversion to an index, and the selected start cannot exceed the number of lines. Diff ranges are generated from the same validated texts and tracked line windows. Streaming edits check the target ranges before reconstructing bytes.
- Interrupted authorization and hook budgets must withhold effects. A truncated stderr buffer may be discarded, but raw activity is retained for the progress observer. An interrupted job read position is uncertain. Existing owned commands must remain available for cleanup.

- Native-vault debug checks observe the exact stable variant passed into the successful transition. Shell admission and retained file-handle counts each decrement once in the drop of the matching permit. No externally supplied count or competing release can bypass acquisition. File-diff and redaction debug checks compare the encoder's measured output with its bounded buffer. Tool projection receives at least 256 bytes, enough for the longest omission marker and the internally generated UUID. None of these debug checks grant authority or replace input validation.

## Observed results

The focused 26 December macOS Arm64 run used `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test -p kuru -p kuru-connectors --locked --all-features --lib --test terminal --test cli --no-fail-fast` with connector, UI and export filters and one test thread. The connector library passed 71 tests in 19.50 seconds. The shared terminal binary separately reported an outdated singular-turn expectation documented in `carry-checked-terminal-state`.

- `permissions::`, real shell and job checks kept scope, denial, post-switch invalidation and one-use grants separate. `interrupted_budget_refuses_commands_and_annotations_even_after_lease_drop` closed admission after interrupted accounting. `interrupted_output_position_refuses_reads_but_keeps_job_cleanup` observed a refused read and retained cleanup.
- The isolated subscription fixtures covered an initial error, a rejected login refresh, a missing current login and a replacement account. `replacement_login_rejects_old_provider_before_sending_pending_context` passed. No user login or live provider participated.
- `interrupted_real_file_effect_stays_prepared_after_reopen`, RPC owner release, `interrupted_diagnostic_withholds_the_partial_tail`, `redaction::` and `tool_result::` passed. They checked receipt uncertainty, marker boundaries, split and invalid text, and the exact projected byte budgets, including the job handle after truncation.

The first strict production Clippy invocation caught another unreachable arm in prepared search admission. Search now checks a complete bounded pattern once, preserves the distinction between glob discovery and grep matching, and routes unproven input to the existing serial path. The focused search verification tests the invalid or missing pattern without opening retained descriptors.

The prepared host checks passed through mise with a locked workspace and a single compiler. Production-only Clippy for `kuru-connectors` and the `kuru` library and binary denied `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented` and `unreachable`. The host all-features all-targets Clippy and typecheck passed for both packages. Windows x64 Clippy passed for both plus `kuru-memory` with the package-declared C stand-ins and the checked x64 engine archive imported offline. This exercised Windows compilation only. `mise run lint:tooling`, `mise run cospec:managed:check` and `git diff --check` passed.

The final connector search check passed all five selected cases on macOS. The prepared read fixture executed both a grep and a glob against the retained `a.txt`, routed malformed and absent patterns to serial admission, and observed zero retained file handles at each release. The remaining checks covered bounded paging, per-candidate authorization, protected directories and hard links.
