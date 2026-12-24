# Verification

## 1. Grants and storage [critical]

- [x] 1.1 @integration (agent) Exercise absent, named, dynamic and denied profile access with changing identity and version evidence. -> The full core suite passed. New grant and declaration cases checked absent and explicit none, named independent read and write, active additions, retirement and replacement, withholding intervals, candidate and phase denial, unknown identifiers and mode version changes.
- [x] 1.2 @integration (agent) Check ordered pages, write attribution, correction, refusal, receipt recovery, prior revisions, export, backup, restore and purge with actual personal stores. -> Ten real-store and wire checks passed after reviewing the 2.22 to 2.24 pin diff and running again without recording. The owner fixture checked ordered paging, denied actor writes, hidden and stale targets, lost-reply proof, corrections and earlier revisions, export, backup, restored profile, purge and retained identity.

## 2. Consent and use [critical]

- [x] 2.1 @eval (agent) Capture part requests in two projects with a writer, reader and excluded part, including a confirmation-only reader. Recheck withheld, disabled and changed recipients and the existing mode baselines. -> All 25 focused runtime cases passed. The shared profile fixture captured direct writer, suggesting reader, excluded part and confirmed-only reader requests in two projects, with changed account and disabled access. Existing mode baselines, item grants and held transfer checks stayed green.
- [x] 2.2 @runtime (agent) Verify the pending correction and human approval path with exact reviewed state and rejected stale approval. Check private arguments stay out of saved requests. -> The same two-project fixture proved a cross-page correction, rejection of stale review, exact human confirmation and a changed recipient before dispatch. A hook rewrote an addition, denied a second one and repeated private text. Stored history and the serialized turn withheld the arguments, companion and annotation. Legacy projection tests covered saved rows and compaction.

## 3. Personal controls [critical]

- [x] 3.1 @e2e (agent) Exercise independent CLI maintenance and native terminal review, including cancellation and protected content. -> Two real CLI fixtures passed with project-independent first add, list, correct, forget, refusal, backup and restore. The macOS PTY opened /personal profile, cancelled review, resized, confirmed with F2 and checked the saved entry with zero conversation turns. The CLI help and closing-scope checks passed.
- [x] 3.2 @regression (agent) Verify affected package lint, type checks, repository, public documentation and Cospec. Identify native CI still pending. -> Core, memory, runtime and TUI host lint and type checks passed. Memory, runtime and TUI Windows-target lint passed after fixing the PTY fixture to release the Windows sandbox. Repository rules, formatting, docs build, links, content and managed Cospec checks passed. Native Linux and Windows behavior and coverage remain CI work. Live accounts were deferred by the user.
