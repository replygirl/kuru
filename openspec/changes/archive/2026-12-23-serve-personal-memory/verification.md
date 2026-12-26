# Verification

## 1. Checked admission [critical]

- [x] 1.1 @integration (agent) Foreign identity, data or workspace evidence fails before provisioning or attachment. Existing project identity checks remain active. -> The admission fixture on macOS refused a foreign workspace, a mismatched data directory or scope, and a removed marker. Both personal slots remained empty. Handshake and existing project lock fixtures passed.
- [x] 1.2 @integration (agent) A personal owner rejects private project rows, unrelated personal addresses and driver operations without publishing a new revision. -> A real owner refused session creation and presence, private history, foreign owner and identity requests, raw aliases for notes, project state and invalid writes. The same connection remained readable and its revision was unchanged.

## 2. Real storage and recovery [critical]

- [x] 2.1 @e2e (agent) Separate native clients in different directories reach one real Dolt owner and find both writes after owner retirement. A second personal identity cannot see them. -> Two compiled starter processes in separate macOS working directories reached one generation. After retirement a new generation returned exactly the two process IDs with both recorded session origins. A separately initialized real store had no rows. Both lifecycle checks passed.
- [x] 2.2 @integration (agent) An interrupted personal write reconciles against the same store without replay, and replacement evidence fails closed. -> A held successful reply was dropped and the writer remained fenced. A sibling wrote a second note and a separate named record. The old owner retired, the successor confirmed the exact earlier receipt, and each row appeared once. Removing the marker then blocked the live reader and writer with all rows intact.

## 3. Compatibility and documentation

- [x] 3.1 @regression (agent) Existing project admission, stored layout, owner cleanup, private protocol pin, static and documentation checks. -> All 38 focused real and contract checks passed on macOS. Correction from the merged diff of #434 and its parent. Both declare protocol 2.16 and the checked surface is unchanged. Host and Windows target memory lint, type, format, repository, managed Cospec and docs checks passed. Native Linux and Windows execution and workspace coverage remain with CI.
