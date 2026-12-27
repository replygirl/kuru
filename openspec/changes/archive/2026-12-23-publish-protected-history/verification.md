# Verification

## 1. Admit one project [critical]

- [x] 1.1 @integration (agent) Exercise occupied storage, denied key access and a scoped stopped-store conversion under the managed owner -> Passed. The bundled engine fixture rejected a retained session, an unanswered first enrollment and an unavailable synthetic key provider. Stored bytes matched the preflight scan. The same owner converted after an explicit isolated enrollment.
- [x] 1.2 @integration (agent) Confirm the published store keeps its instance, reads, logical revisions and branch history with no plaintext predecessor -> Passed. The replacement retained the live instance, revision list, candidate tip, private content and an operation receipt. A closed-tree scan of the managed memory root found no UTF-8 or UTF-16 sentinel. The separate prior backup remained readable.

## 2. Recover interruptions [critical]

- [x] 2.1 @integration (agent) Terminate an isolated conversion process during reconstruction and between the two moves. Reopen the exact original and prove no new store replaced it -> Passed. Isolated child exits during reconstruction, after both owners closed and after the first rename all left the original recoverable. Ordinary writable admission retained its exact physical identity and data.
- [x] 2.2 @integration (agent) Stop after publication and during cleanup. Authenticate an explicit retry, reject substitutions and prove the second attempt is idempotent -> Passed. Forced exits after publication and on each side of predecessor removal preserved later writes. An unavailable simulated keychain and a substituted predecessor both refused cleanup. Explicit retries finished once and then returned already sealed.
- [x] 2.3 @integration (agent) Exercise pending conversion against purge and a competing restore. Verify prior legacy suppression and other projects are unchanged -> Passed. Pending conversion refused a purge and a restore into the gap between renames. A previous import suppression choice remained set, unrelated content stayed intact and an original backup restored into a second project could itself be converted.

## 3. Engineering checks

- [x] 3.1 @regression (agent) Run scoped memory and backup tests, lint, formatting, type checks, docs and Cospec validation -> Passed on macOS. 24 selected memory tests passed after package prefetch, including managed backup, purge, sealed search with restore, key checks, private replay and interrupted sealing. Host and Windows-target Clippy, all-target type checks, format, repository metadata, docs build and link checks, managed Cospec drift and strict validation passed. Native Linux and Windows runs and workspace coverage remain CI work. No user keychain, provider credentials, external service or release was used.
