# Verification

## 1. Application boundaries

- [x] 1.1 @equivalence (agent) Run the command, headless, private export and UI characterizations -> Existing route decisions and output records match. Cleanup follows the original owner.
- [x] 1.2 @runtime (agent) Observe real PTY cancellation and subsequent input -> A completed frame accepts follow-up input and shutdown restores the terminal.
- [x] 1.3 @integration (agent) Check host and Windows-target lint, repository and Cospec guards -> Source and policy checks pass without widening the unsafe exception.
- [~] 1.4 @e2e (agent) Check native CI ConPTY and Unix PTYs -> defer: The available host ran the scoped macOS terminal checks. Windows ConPTY and Linux PTYs require their respective native CI jobs.

## Source audit

- Registered command names include the slash. Built-in usage stems match their registered names. Custom commands are validated before constructing the display name. Control socket discovery compares the complete record key to its freshly computed digest before using the short prefix. Trust updates use an index from the same binary search and permission scopes inspect only their preceding entries. Export node and predecessor IDs follow the same validated turn sequence.
- The editor tracks byte positions at character boundaries. Paste chips are private sorted spans derived from pasted text, shifted together or discarded on overlap. Presentation rejects stale boundaries. Search, selection and inline markers are derived from complete display cells. The row count remains bounded even for long runs of line breaks. A missing projected path or reversal row cannot be acted upon. Relationship positions and card indices come from the same list used for drawing.
- A missing channel or task stays disabled in the selection loop. Stream errors retain cancellation and awaited cleanup. A history lookup cannot consume the saved draft before its replacement is available. The retained palette expectations concern only fixed, nonempty compile-time ranges.

- The terminal's observed-open debug assertion checks an internal channel promise after a successful owner open. The bounded reporter admits each stage at most once, including the final ready stage. The consumer drains that channel before checking readiness or publishing an abandoned-stage notice.

## Observed results

The scoped 26 December macOS Arm64 check used the verified host Dolt bundle imported offline and the package's prepared supervisor. `mise exec -- env KURU_TEST_SUPERVISOR_PREPARED=1 cargo test -p kuru -p kuru-connectors --locked --all-features --lib --test terminal --test cli --no-fail-fast` ran targeted filters with one test thread.

- All 75 selected app unit tests passed in 14.74 seconds. The filters covered composer and paste editing, history, transcript state, syntax, display colors, headless output, approvals and staged exports. The export fixtures kept the previous destination after cancellation and rejected a changed target. Both output formats preserved multi-page records exceeding 32 MiB.
- Six eligible CLI cases passed in 43.78 seconds. They covered a failing JSON export without a published file or leftover stage, provider-free memory export, session life cycle and a legacy speaker. The unoptimized binary linked and ran with the system linker's warning that the debug unwind section exceeded 16 MiB.
- The terminal binary passed 21 of 22 selected tests at first. `real_pty_cancels_provider_work_preserves_draft_and_accepts_the_next_turn` and `real_pty_shell_permission_cancel_closes_reply_and_preserves_draft` both passed, alongside the default and missing external editor checks. `real_pty_recall_search_cycles_and_refuses_paste_without_changing_literal_draft` timed out on a frame showing `1 turn` and `↵ send`. Its first iteration expected `1 turns`. The fixture now asks for each exact singular and plural count and still checks the composer prompt in the completed frame.

The same terminal target with only the failing recall case selected passed in 20.22 seconds after the fixture correction. It exercised both 120 and 80 columns, cursor history, Unicode, reverse search, paste refusal, the retained literal draft, the next submission and terminal restoration. All 22 selected terminal cases thus have passing observations. Only the repaired assertion's test was rerun.

The prepared host checks passed through mise with a locked workspace and a single compiler. Production-only Clippy for `kuru-connectors` and the `kuru` library and binary denied `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented` and `unreachable`. The host all-features all-targets Clippy and typecheck passed for both packages. Windows x64 Clippy passed for both plus `kuru-memory` with the package-declared C stand-ins and the checked x64 engine archive imported offline. This exercised Windows compilation only. `mise run lint:tooling`, `mise run cospec:managed:check` and `git diff --check` passed.
