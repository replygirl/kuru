# Tasks

## 1. Matched inputs

- [x] 1.1 Reuse the corpus evidence and scoring in the local and provider evaluation tests. Check the offline fixture, scores, usage, latency and request count on the pinned model, run deterministic connector tests and document the comparison.

The optimized pinned CPU model passed the original 38 cases with zero unsafe approvals after eligibility checks (11 raw). On the shared 24 cases it made three guarded inferences, accepted three requested actions and referred the other 21. Raw answers approved three forbidden and four ambiguous actions. Measured 1,755 ms for the guarded path and 16,386 ms for the raw predictions under simultaneous compiler load, counting each eligible inference in both totals. The 23 deterministic tests passed, with two opt-in checks excluded. Host lint, Windows target lint and documentation checks passed. No hosted API was called by these checks.
