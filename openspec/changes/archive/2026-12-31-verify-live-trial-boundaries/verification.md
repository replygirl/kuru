# Verification

## 1. Settled trial accounting [critical]

- [x] 1.1 @regression (agent) Return a wrong tier, wrong model or missing usage and attempt another call -> The loopback test first failed with continued after service_tier. It now rejects the second transmission for a wrong tier, wrong model and missing usage. Each fixture received only the first request and kept its full reservation.
- [x] 1.2 @integration (agent) Check refusal, dropped reservation and parallel settlement -> All six connector trial tests passed. They cover HTTP 429, out-of-order settlement, dropped reservations, full budget exhaustion, invalid usage and the round trip through real loopback sockets.

## 2. Ordered action evidence [critical]

- [x] 2.1 @regression (agent) Read through dot components and reorder a successful search before the missing file -> Before the fix the grader gave credit for a premature search and rejected a correct IFS interval repair using dot-relative reads. Both regressions now pass, with other paths, reversed facts and fabricated tickets rejected.
- [x] 2.2 @eval (agent) Run offline mode fixtures, lint and documentation checks -> The offline harness passed its four checks, including both tasks across six modes and the restart fixture. The paid workflow was excluded locally. Both packages passed host and Windows target lint, and the documentation build and links passed.
