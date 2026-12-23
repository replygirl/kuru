# Verification

## 1. Checked worktrees [critical]

- [x] 1.1 @regression (agent) Queue admission behind a held worker, change a Git mapping and reject it on release -> Before offloading, the single-worker regression failed with “service checked Git records inline”. After the change that same probe stayed pending behind the held worker and rejected the altered Git mapping on release.
- [x] 1.2 @integration (agent) Open linked sessions, inspect a separate historical store and retain exact project ownership -> Nine focused memory tests passed with real local and managed stores, including ordinary backup, remap and separate-store reads. All eight macOS worktree fixtures passed, including actual Git creation, move and removal, retained startup identity, changed projected directories, copied metadata and symlink refusal. The eleven selected runtime tests also passed.
- [x] 1.3 @e2e (agent) Resume across a linked checkout with denied and accepted workspace authority -> 21 macOS app tests passed. A native terminal retained the original session after refusing the destination and used its actual root on acceptance. The headless route and file checks, account refusals, separate-store operations, backup restore, doctor checks and exit handoff passed.

## 2. Scheduling [critical]

- [x] 2.1 @integration (agent) Run the merged repository blocking audit and check retained identity call sites -> Before integration cleanup the repository audit identified 29 blocking calls. After moving the checks the same audit passed, with no new exceptions. Revalidation of the stopped restore stage still immediately precedes atomic publication.
- [x] 2.2 @regression (agent) Run scoped lint, typechecks, formatting, docs and managed-drift checks -> Memory, runtime and TUI host lint, Windows-target lint, host typechecks, workspace formatting, docs build and link checks, managed drift, repository checks and full strict spec validation passed. The private 2.6 protocol fixture passed without re-recording. Native Linux and Windows execution and aggregate coverage remain with CI. No live accounts used.
