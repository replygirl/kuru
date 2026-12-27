# Verification

## 1. Capture project files [critical]

- [x] 1.1 @integration (agent) Capture a real image through the permission service and replace its source -> An approved file_read for a 4096×4 PNG named review.txt produced 2048×2 pixels. Rewriting the source preserved the captured block.
- [x] 1.2 @integration (agent) Exercise denied, review-required, escaped, substituted and invalid file inputs -> Seven connector checks passed, including denial, a required review, hard-link substitution during review, private state, root escape, over-limit files, animation, invalid data and underlying image rules.

## 2. Attach in the terminal [critical]

- [x] 2.1 @e2e (agent) Drive a real terminal with an existing draft through attach, failure, removal and send -> The macOS accounts::images terminal fixture passed. Alt+I showed the file name, scaling and ordered selection. Deletion, Escape, unsupported format, truncation, animation and a 20 MiB + 1 file kept the prompt and sent nothing. The sent transcript showed [image: image/png].
- [x] 2.2 @eval (agent) Inspect actual subscription fixture requests and attempt a stale or unrelated local ticket -> Both accounts::images fixtures passed against an isolated local ChatGPT route. Only typed image blocks carried the expected data URLs. Replacing the selected file before terminal submission preserved the exact prepared image. prepared_image_is_bound_to_one_ticket_and_the_original_message passed for unrelated, withdrawn, changed, repeated and wrong-session tickets.

## 3. Attach on Run [critical]

- [x] 3.1 @integration (agent) Use repeated image options, redirected input and an unmet permission in a real process -> The macOS binary sent two checked images in order with a redirected text file on stdin, reported 4096×4 to 2048×2 on stderr and left JSON intact. File-read ask and deny both returned status 3, distinct JSON categories, empty stdout and no provider activity.
- [x] 3.2 @e2e (agent) Run with matching or changed IDs and files and bad media -> The real process reused the session and turn ID from an equivalent argv prompt with no provider activity. Changed prepared pixels returned status 2. Unsupported, truncated, animated and oversized input each gave image_rejected with the corresponding reason and no new provider call.

## 4. Compatibility

- [x] 4.1 @integration (agent) Run affected local tests and lint, docs and CoSpec checks -> Local macOS passed 7 connector checks, 21 headless, composer and shell-support units, and two real terminal and CLI image tests with a loopback issuer. Six queue and rendering regressions passed after adding an Alt+I reattachment reminder for withdrawn input. Package typechecks, Cargo format, host and Windows-target Clippy, repository checks, documentation format, build and links, and strict active CoSpec validation passed. Native Windows and Linux behavior await CI. Live subscription and coverage were not run in this worktree.

## Integration checks on 2026-12-26

Six selected UI cases passed on macOS. An attachment survived a refusal before recording. A prepared MCP selection that started no turn went back to the composer. The two drafts stayed distinct.
