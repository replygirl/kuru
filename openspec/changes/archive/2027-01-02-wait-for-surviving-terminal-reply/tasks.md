# Tasks

## 1. Session handoff

- [x] 1.1 Check the final frame predicate in `apps/kuru-tui/tests/terminal.rs` before sending Enter and verify that the old reply can acknowledge an unsubmitted draft.
- [x] 1.2 Give the surviving turn a distinct final reply in that fixture and verify repeated real PTY runs preserve exactly five prompts after restart. The archive commit follows this one.

## Reproduction

The [macOS coverage failure](https://github.com/replygirl/kuru/actions/runs/53259878927/job/164936584962)
reported `composer entries lost or manufactured`. In a separate negative
control the terminal received the final draft without Enter. The original
predicate reported a completed frame before submission. The unchanged
restart assertion then failed with that exact error. The committed test
restores Enter and uses a unique provider reply for the surviving turn.

Five consecutive macOS Arm64 runs of
`two_fresh_terminals_share_owner_and_keep_private_sessions_through_eof`
passed after the change. Each run opened two real terminals and checked
the restarted owner's exact set of five prompts, session attribution and
current-session priority. The wait uses the existing completed-frame check
and timeout.

The initial library guard flagged two fixture constants before the
`closing` call. Both live inside its async block now. The guard scanned
the updated terminal source successfully. Formatting and TUI Clippy
passed on macOS Arm64.

The full terminal test target passed 245 enabled tests, including this
case. Six opt-in tests were ignored by the ordinary package task. The
Windows x64 target also passed Clippy after the scope adjustment.
