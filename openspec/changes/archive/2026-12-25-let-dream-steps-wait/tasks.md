# Tasks

## 1. Admit dream steps without blocking others

- [x] 1.1 Add tests for a step during a backup and for a step whose client leaves, each beside another session's requests, and verify that both fail when the step queues for the gate.
- [x] 1.2 Count running requests and backups, wait for their completion without holding anything and end the wait with its client, and verify those tests and a direct test of the gate's rules.
- [x] 1.3 Describe the behavior in `docs/memory.md` and verify that the private protocol pin is unchanged.

## 2. Corrections after review

- [x] 2.1 Let an ordinary open attach while a live coordinator holds the publication, and verify that both stores open and accept work beside a waiting dream.
- [x] 2.2 End the wait when the dream is cancelled, settle the decision over a new connection, and verify both while the awaited request still runs.
- [x] 2.3 Make the backup check require the owner's refusal, and state in `docs/memory.md` when the project's store refuses requests.
