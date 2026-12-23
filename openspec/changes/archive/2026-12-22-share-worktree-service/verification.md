# Verification

## 1. Shared project ownership [critical]

- [x] 1.1 @e2e (agent) Use real Git records and the bundled owner from linked and main workspaces -> `real_git_links_move_and_delete` started two managed clients from independent linked checkouts in a child without Git on PATH. The generation and note matched. A fresh main generation read the same note after both clients and the first owner closed.
- [x] 1.2 @integration (agent) Exercise an absent projected suffix and a mismatched project -> The Git fixture refused a copied checkout before creating storage, never created a branch-only suffix in the main checkout and kept its peer reading after the first workspace disappeared.

## 2. Native authority [critical]

- [x] 2.1 @integration (agent) Drive distinct sessions, attempt conflicting selection and change a link -> The native driver fixture held two distinct claims on the same owner. A duplicate returned `Draining`. The foreign catalog selection and changed Git link failed with the original proof retained.
- [x] 2.2 @integration (agent) Capture or restore shared project provenance through the native image path -> `managed_backup_keeps_writer_admitted_and_restores_the_captured_cut` backed up through a linked checkout, kept concurrent writing admitted and restored to a different project through its linked checkout. The exact remap fixture kept absent worktree records unavailable.

## 3. Delivery checks

- [x] 3.1 @regression (agent) Run related memory tests, formatting, lint, docs and Cospec checks -> macOS passed eight linked-worktree tests and 22 focused memory library tests, followed by the exact remap and native Git cases on final source. Host and Windows-target memory lint, typecheck, formatting, documentation build and links, repository metadata and managed Cospec checks passed. Native Linux, Windows and coverage remain for CI.
