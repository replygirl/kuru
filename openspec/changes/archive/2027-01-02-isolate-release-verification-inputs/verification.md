# Verification

## 1. Release evidence [critical]

- [x] 1.1 @equivalence (agent) Compare the delivery suite before and after extraction -> All 550 original delivery tests passed before extraction. All 553 passed afterward with the three new fixtures, including all original release, installation and workflow cases.
- [x] 1.2 @integration (agent) Exercise public release selection through local HTTP with synthetic digests -> The local HTTP fixture authenticated the predecessor bundle and bootstrap files, limited the synthetic token to the listing API and rejected bad tags, manifests and assets.
- [x] 1.3 @integration (agent) Replay an isolated Windows verification against generated assets -> The verifier read real generated archives and replayed the isolated install and two memory turns. Only matching evidence produced the expected target, digest, revisions, engine version and confirmed cleanup. Faults withheld the receipt.
- [x] 1.4 @regression (agent) Check host and Windows targets with fixtures compiled out of the normal helper -> The delivery build and both host and Windows target lints passed. Only test builds include the loopback route and command replay. The native entry point still checks the host and selects the anonymous client and real installer.

## 2. Hosted checks

- [~] 2.1 @runtime (agent) Inspect the native installation and previous-release jobs -> defer: Inspect the full installation and update matrix on the next main or merge group run. These local fixtures neither publish nor replace native acceptance.
