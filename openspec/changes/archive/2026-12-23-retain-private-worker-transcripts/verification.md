# Verification

## 1. Private writer [critical]

- [x] 1.1 @integration (agent) Record a session's parent and child worker entries against a managed project -> The managed worker transcript test read the same session, part, turn and parent on two workers. The reader observed an unfinished cut followed by a returned parent and a failed child. A separate project recorded a limited reply.
- [x] 1.2 @integration (agent) Attempt invalid, duplicate, oversized or post-terminal writes -> An initial service fixture exposed missing authority on reservation. Session-keyed conditional writes now reject an unclaimed or read-only writer. The rerun confirmed one of two concurrent starts succeeds, the other cannot overwrite it, malformed and oversized entries are absent, and neither settlement nor driver re-selection reopens a closed handle.

## 2. Owner inspection [critical]

- [x] 2.1 @integration (agent) Inspect an earlier revision while another checkpoint commits -> The managed reader followed 35 ordered entries across two pages at the pre-settlement revision while the writer appended another. A fresh read returned 36 entries. A different session could neither read nor claim the worker as parent.
- [x] 2.2 @runtime (agent) Place sentinel text in the private stream and exercise session, history, search, fork, export, removal and reopen paths -> A real managed Dolt fixture found the sentinel only on an explicit private read after session removal, close and reopen. Actor history, tool-inclusive memory search and public transcript pages used by session export omitted it on the original and fork. The application export command is covered with the operator surface separately.
- [x] 2.3 @integration (agent) Purge a disposable managed project and open it anew -> The fixture purged its own project after closing it, checked a positive removed-tree count, reopened fresh memory and could no longer retrieve the selected worker.

## 3. Compatibility

- [x] 3.1 @regression (agent) Check existing memory reads and the private transport, lint, docs and repository checks -> macOS passed all five focused tests including managed message paging, state cuts and the unchanged private protocol pin. Both worker tests passed again with the driver loss case. Formatting, all-feature all-target memory Clippy on macOS and the Windows target, docs build and content, and repository checks passed. Native Windows and Linux execution and workspace coverage remain CI checks. No live credentials were used.
