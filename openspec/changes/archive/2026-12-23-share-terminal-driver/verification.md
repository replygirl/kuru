# Verification

## 1. Terminal client [critical]

- [x] 1.1 @integration (agent) exercise shared admission, suspension, ordering, owner-specific withdrawals, decisions and cancellation -> All eleven runtime control tests passed, including suspension, concurrent admission, withdrawals, authenticated cancellation and review loss. The CLI review tests also refused mismatched or incomplete displays and checked nested authority separately.
- [x] 1.2 @e2e (agent) attach a real relay to a PTY host, observe, enable drive, send prompts and disconnect -> Three native macOS PTY tests passed against real control clients. They compared both transcripts, drive access, queued order and editor return, checked that terminal commands stayed local and exited cleanly.
- [x] 1.3 @regression (agent) repeat PTY streaming, queue, approval, instruction, picker, shell, cancellation and cleanup cases -> Local queue, cancellation, approval, custom instruction, stream, session and shell PTYs passed. The help tests inspect successive completed screens with the larger registry. Repeated at 80 and 120 columns for the picker.
- [x] 1.4 @runtime (agent) exercise last departure and a changed session -> The detached client's already accepted answer was retained. The session-change PTY refused /new while attached, admitted it after detach, rejected the stale attachment and restored observation-only access on the new endpoint.

## 2. Compatibility

- [x] 2.1 @equivalence (agent) re-run the existing headless controls and documentation checks -> All twelve CLI control integrations passed across headless and terminal clients, including two writers, owner loss, prompt reviews and catalog changes. Public site links, commands and anchors passed.
- [x] 2.2 @integration (agent) run repository checks, host and Windows-target lint and strict validation -> The store-closing guard, repository checks and host and Windows-target Clippy passed locally. Native Windows interaction and instrumented coverage remain for CI because this host is macOS.
- [x] 2.3 @regression (agent) press Esc while `/new` is selecting a session, then send a prompt -> A review found the composer still bound to the previous host. The new loop case failed with no provider request before the correction. The prompt now runs in the new session and the previous session stays empty.
- [x] 2.4 @regression (agent) lose the reply to one prompt's history write on a managed store and send another prompt -> The new case failed with "save the submitted project prompt". The local driver now reconciles before that write, as the earlier terminal did. The second prompt completes and each text is recorded once.
- [x] 2.5 @regression (agent) ask for a file whose exact scope is too long to show -> The host offered nobody that request, so the terminal was refused without a question. The new review and macOS PTY cases failed on the missing prompt. The terminal now sees the reason and can allow one use or deny it. An attached driver, a delegate and a wire owner still get no question.
