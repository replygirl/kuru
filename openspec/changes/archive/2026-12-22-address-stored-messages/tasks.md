# Tasks

## 1. Revision-aware storage

- [x] 1.1 Check signed sequence and deleted high-water behavior against a real restarted store. Verify no forgotten identity is reused.
- [x] 1.2 Add logical namespaces, scoped exact lookup and revision-pinned traversal. Verify ordered edge and named reads, wrong scopes, missing anchors, byte limits, historical schema and layout changes.
- [x] 1.3 Prove identity retention in managed backup remap and continuation across concurrent append, forget and candidate promotion. Verify the exact captured sequence and changed flag.

## 2. Project and actor boundaries

- [x] 2.1 Add private service and facade operations. Verify typed scope refusal, read-only parity and the regenerated operation pin without recording.
- [x] 2.2 Verify historical isolation in actual provider capture and rerun the four mode baselines and existing history, notes, export and transcript regressions.

## 3. Delivery

- [x] 3.1 Document identity, authorization, ordering and continuation limits. Verify formatting, host and Windows-target lint, documentation, strict validation and managed drift, then archive.
