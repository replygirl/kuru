# Dependencies

## Blocked by

- [x] `project-memory-service` — checked per-project memory handles *(archived 2026-09-23)*
- [x] `session-scoped-memory-provenance` — indexed appends with a physical session identity *(archived 2026-09-22)*
- [x] `phase2-composer-parity` — canonical drafts, paste chips and search *(archived 2026-10-05)*
- [x] `conditional-state-publication` — serialized project mutations and concurrent state boundaries *(archived 2026-10-05)*
- [x] `concurrent-session-admission` — memory owner checks the session driver *(archived 2026-10-05)*
- [x] `restorable-memory-backup` — checked project history scope on restore *(archived 2026-10-06)*
- [x] `queue-terminal-input` — ordered dispatch and draft ownership *(archived 2026-12-22)*
- [x] `terminal-command-palette` — command and argument completion *(archived 2026-12-22)*
- [x] `composer-file-mentions` — completion edits for file paths *(archived 2026-12-22)*
- [x] `select-copy-messages` — bounded terminal writer and pointer targets *(archived 2026-12-22)*

## Soft-blocked by

None.

## Coordination

The maintainer approved the roadmap dependencies and delegated implementation.
The integrated branch contains every provider above. There are no sibling
changes in this worktree. Independent protocol edits will be reconciled on
integration with a fresh version and pinned fixture.
