# Verification

## 1. Spending and service boundaries [critical]

- [x] 1.1 @integration (agent) Exercise real HTTP clients on loopback without service keys -> Loopback tests passed for both decision protocols, a 429 with no retry and the Messages Batch creation, polling and results sequence. No live keys were used.
- [x] 1.2 @regression (agent) Check budget, malformed answers, missing credentials, ordering and duplicate IDs -> The plan bound, unknown, missing and duplicate labels, arbitrary result order and wrong IDs passed the offline contract checks. The ignored binary refused local execution before opening any connection.
- [x] 1.3 @integration (agent) Check the manual workflow, selected test binary and normal CI configuration -> The workflow command built and selected one test executable with the requested ignored test. A local invocation refused the missing fresh main dispatch. Only the corresponding manual execution step references each secret.

## 2. Scoring and parallelism

- [x] 2.1 @eval (agent) Exercise identical cases through each scoring format -> The offline permission corpus passed with 7 allow, 10 deny and 7 ask controls. Tests exercised single, two-question and grouped requests with one usage record per transmission.
- [x] 2.2 @runtime (agent) Measure preapproved parallel reads with review attached -> `mise run eval:harness` passed both tests. Two independent reads reached the barrier together with zero classifier calls in a 377 ms controlled turn. All six modes completed the recovery fixture.
- [x] 2.3 @integration (agent) Run repository checks, documentation and lint -> Nine reviewer tests passed with the paid check ignored. Connector and runtime lint, tooling checks, formatting and `mise run docs:check` passed.
- [~] 2.4 @benchmark (agent) Run authorized comparisons after the workflow reaches main -> defer: GitHub requires the new workflow on main for dispatch. Run the approved comparisons after merge and record live observations separately.
