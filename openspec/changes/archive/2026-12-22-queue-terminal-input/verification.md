# Verification

## 1. Ordered dispatch and controls [critical]

- [x] 1.1 @e2e (agent) drive completed PTY frames against a gated provider -> Gated macOS PTYs at 100 and 80 columns observed separate responses in order. Selection and discard removed a sentinel, take-back moved an edit to the tail, and a multiline Unicode paste, live paste chip and mid-word cursor survived the drain.
- [x] 1.2 @e2e (agent) queue settings between prompts and invoke session commands while busy -> The fixture received the old and new models on opposite sides of a queued selection. Busy /new left the command editable with a reason.
- [x] 1.3 @integration (agent) exercise permission and instruction priority -> The same file write prompted again on the next queued turn. Denying it preserved the first write. Both review handlers kept the draft and selection on queue keys.

## 2. Recovery [critical]

- [x] 2.1 @e2e (agent) cancel, fail, change sessions and quit with waiting entries -> Real PTYs cancelled and failed held requests, returning three lines in order and listing the unexecuted command. Quit reported two entries unsent. Real /new and /sessions completions through the event-loop settlement handler returned all messages and ran no turn.
- [x] 2.2 @unit (agent) exercise byte limits, selection, command take-back and paste ranges -> Unit tests restored a full 128 KiB draft, preserved paste ranges and cursor, kept command text separate, and checked limited and session-changing results.

## 3. Platform and documentation

- [~] 3.1 @integration (agent) exercise native terminal queue checks on Windows -> defer: native Windows ConPTY runs on PR CI. The shared fixture compiled and linted for Windows on macOS, including native F9 and Alt key records.
- [x] 3.2 @regression (agent) run terminal regressions and documentation checks -> 83 library cases and 8 real terminal tests passed on macOS. Docs build and content checks, format, host and Windows target lint passed.
