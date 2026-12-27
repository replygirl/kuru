# Verification

## 1. Protect the configured list [critical]

- [x] 1.1 @integration (agent) Load explicit pools under typed overrides, managed locks, inactive and legacy sections and compare with the JSON schema -> 14 reference and selection cases and two schema cases passed. The approved member order affected the manifest. A dormant reserve could not be interpolated into a model, explicit legacy keys conflicted and managed constraints rejected a replacement.
- [x] 1.2 @e2e (agent) Change only the reserve or order in a repository, observe the CLI and two loopback peers -> Both CLI pool fixtures passed with disposable peers. First use and both changes to the ordered list blocked discovery until approval. The approved request used the first key at the selected endpoint, with no call to the other host or need for the unset reserve.

## 2. Advance only on an explicit rejection [critical]

- [x] 2.1 @runtime (agent) Exercise API-key HTTP 429, 500 and 503, a replacement success and exhaustion -> The real peer cases passed in a 28-case connector batch. Three sends preceded the replacement, three credentials exhausted after nine sends total and a final valid minimum delayed the next key. A wait exceeding the clock stopped the operation.
- [x] 2.2 @integration (agent) Supply quota, billing, auth, cancellation, failed transport, malformed and partial exchanges -> Quota and billing codes, failed authentication, cancellation during dispatch or pacing, transport loss, a malformed exchange and interrupted output each stopped without selecting a reserve. Assertions checked fixed errors and no key or request-body leaks.
- [x] 2.3 @runtime (agent) Continue a tool call, change actor and start another turn after a reserve succeeds -> Replacement ownership and refused tool-receipt cases passed. A Chat Completions peer retained only its own calls. Actor and next-turn requests went to the primary key and the nested worker bound held.

## 3. Reconcile attempted sends [critical]

- [x] 3.1 @integration (agent) Settle a managed ledger, reopen, replay changed evidence and read older duration records -> All seven scoped memory cases passed with the protocol pin unmodified, including attached reply recovery, exact replay, the validator and the reopened usage report. The first attached fixture invalidated its connection by submitting intentionally conflicting proof. The corrected fixture tests success separately from the direct store’s conflicting-proof test.
- [x] 3.2 @e2e (agent) Run a conversation through a real binary, inspect cost and durable evidence with sentinel credentials -> The two PTY checks and the cost-view unit fixture passed alongside the CLI cases and eight targeted runtime checks. The real run attributed every rejected send and answer to team, with request counts and usage matching the attached store. Sentinel values were absent from the report, terminal and active export.
- [x] 3.3 @regression (agent) Exercise existing transport, private protocol, formatting, lint and docs checks -> The final 16 targeted pool, Chat and subscription continuity cases passed, including refusal of a receipt from another operation. Existing single-key, subscription retry and isolation tests also passed. Protocol 2.42 round-tripped with recording disabled. Host Clippy for the five affected packages with warnings denied, formatting, repository metadata, public docs build and content checks passed. This macOS run used synthetic peers. Cross-platform execution and coverage remain with CI and no live credentials were used.
