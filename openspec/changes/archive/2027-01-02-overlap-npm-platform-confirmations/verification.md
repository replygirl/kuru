# Verification

## 1. Publication and recovery [critical]

- [x] 1.1 @regression (agent) Replay five delayed acknowledgements through the publisher with loopback tarballs before and after the fix -> The new regression failed on eaf57a8ef with 1,470,000 ms of scheduled waits, then passed at 390,000 ms. It observed sequential platform writes and verified downloads before the launcher. This is a simulated clock with v0.14.1 delays.
- [x] 1.2 @integration (agent) Exercise the pinned client and isolated issuer and registry with overlapping delays, a rejected upload and a lost response -> The pinned-client loopback fixture stopped after two acknowledged uploads and a third HTTP 503 with 15 seconds of simulated checks. On retry it skipped the two accepted versions, recovered a lost reply, verified all six downloads and kept synthetic secrets out of errors.
- [x] 1.3 @integration (agent) Test partial visibility, timeouts, conflicting evidence and download gates -> All 19 tests passed via mise run //packages/kuru-delivery:test:npm:publish. Two unresolved platforms timed out together at 600 seconds with zero downloads, then resumed with only a launcher upload. A lone missing record used 36 reads. Stale or conflicting evidence and unconfirmed launcher metadata stopped the job.

## 2. Release operations

- [x] 2.1 @integration (agent) Check updated guidance, workflow tooling and cospec records -> mise run docs:check built the site and checked content and links. lint:tooling, cospec:validate (86 specs and this change) and cospec:managed:check all passed. No dependency or lockfile changes.
- [~] 2.2 @runtime (human) Observe the next authorized Release -> defer: No live release or npm publication was authorized. Real service latency and hosted delivery remain for the next scheduled release.
