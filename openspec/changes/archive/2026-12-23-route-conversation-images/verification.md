# Verification

## 1. Shared image data and selection [critical]

- [x] 1.1 @integration (agent) Round-trip a typed image and project user input through a stored rewrite -> Passed two core tests for typed order, serde shape, shared storage and Debug suppression. The managed selective-recipient case preserved both image blocks across a real pre-turn rewrite.
- [x] 1.2 @integration (agent) Prepare ordered images near and above the cumulative caps and fit a history prefix -> Ten connector tests passed. They covered ordered attachment caps and removal, a one-image prefix, invalid content and animation, independent provider limits and a subscription HTTP fixture with typed user and tool inputs.

## 2. Durable local submissions [critical]

- [x] 2.1 @integration (agent) Exercise changed, missing and identical images, safe interruption and reuse against managed Dolt -> Managed Dolt refused changed order and missing input, reused an exact completion without dispatch and rejected altered evidence even after both stored digests changed. A format-3 record missing both digests did not fall back to text. Interrupted legacy text records remained resumable. A two-image context overflow left the transcript, journal and local retry marker empty.
- [x] 2.2 @eval (agent) Record actor requests and public projections under a selective test mode -> A selective three-plus-part profile sent both images once each to the first pair and the speaker, exposing only the rewritten question. A later request by an excluded part received the authorized public record. Resuming an older interrupted turn after an identical later prompt kept exactly two occurrences in each request. The ordinary result and journal held no Base64.
- [x] 2.3 @integration (agent) Inspect a retained session after compaction, close, reopen, note removal, fork and typed export, then purge -> After an interrupted admission, the reopened store supplied the exact original bytes to the resumed request and manual compaction. Forgetting a note left the checked public node and its fork intact. Project purge removed the store. The separate typed export fixture passed with an interleaved session commit.

## 3. Compatibility

- [x] 3.1 @integration (agent) Run focused tests and static checks for affected packages, check the protocol pin without recording, verify docs and validate the change -> On macOS, 18 runtime tests passed for image admission, retry, control, journals and all four reference-mode goldens. Four image tests passed after adding the interrupted older-turn case. Focused context and compaction checks, two core tests, ten connector tests, the memory protocol pin without recording, and the interleaved typed session export passed. Host and Windows-target lint where provided, affected package type checks, Rust and docs formatting and docs verification passed. Live subscription behavior is unverified. Native Windows and Linux execution and instrumented workspace coverage remain with CI.

## Integration checks on 2026-12-26

The real-store runtime cases passed for omitted public and private copies, compaction of the owner only and an image that does not fit. The source text was retained.
