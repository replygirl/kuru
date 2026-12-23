# Verification

## 1. Discovery and user settings [critical]

- [x] 1.1 @integration (agent) Compare main, inside and outside real Git worktrees -> real_git_links_move_and_delete passed on macOS. A checked child process compared the main checkout, an inside worktree and an outside worktree while they shared the project. Each listed only the main checkout's parent, and a stop from the inside worktree applied to the other two.
- [x] 1.2 @integration (agent) Exercise an absent middle store, private stops and bad settings -> discovery_skips_empty_directories_and_respects_private_boundaries passed with a missing intermediate store, a later initialized one, stops at the child and middle directory, and both mismatched and malformed private settings. Missing scopes stayed absent. Settings errors stopped discovery visibly and explicit updates preserved the unrecognized bytes.

## 2. Reader lifetime and errors [critical]

- [x] 2.1 @integration (agent) Inspect live and offline embedded stores and a stale selection -> live_and_cold_probes_release_the_parent_and_refuse_a_replacement passed. Probes added no driver, preserved the revision and allowed the owner to retire. Moving the old store prevented the old selection from initializing a missing store or inspecting its replacement.
- [x] 2.2 @integration (agent) Inspect a busy, damaged and old-schema parent -> Managed maintenance, held owner and startup locks all reported busy. invalid_and_old_stores_are_listed_without_repair_or_upgrade verified the damaged marker and released v1 revision stayed intact, with a subsequent readable parent. The existing released v1 writable upgrade test passed too.

## 3. Command surfaces [critical]

- [x] 3.1 @e2e (agent) Run the fixed CLI under unrelated repository settings and use the terminal command on a real PTY -> Six app unit tests, three CLI checks and a native 120-column PTY passed on macOS. The CLI listed the checked parent even with unusable repository configuration, passed over the empty middle and left its revision and transcript private. A child terminal could inspect a parent held open in another terminal, set a stop and lift it. Both terminal sessions returned cleanly.

## 4. Repository checks

- [x] 4.1 @regression (agent) Check command registration, format, docs, affected Rust packages and Cospec -> Memory and terminal host lint, Windows-target lint and typecheck passed with workspace formatting, repository checks including the async blocking review, managed drift check and the public documentation build, formatting, content and links. The change passed strict validation. Windows and Linux native behavior and combined coverage remain CI work. No live provider was used.
