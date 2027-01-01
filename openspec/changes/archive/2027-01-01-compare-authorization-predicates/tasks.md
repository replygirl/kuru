# Tasks

## 1. Measure independent evidence on synthetic actions

- [x] 1.1 In `choices/eval/comparison.rs`, validate and report named answers for the risk, authority and conflict questions on one request. Verify reversed order, unknown names, missing and contradictory evidence, numerical bounds and a single charge per request in `choices/eval/tests.rs`.
- [x] 1.2 Add eight fixed cases outside the shared score. Verify isolated expected labels, no emitted instructions from replies, a separate tally and the reservation for all 58 requests per choice provider in the plan and HTTP tests.
- [x] 1.3 Document the unchanged shipping verdict and the separate experiment. Verify the offline comparisons, connector lint, documentation and formatting.

## Evidence

All fifteen offline reviewer tests passed. The two HTTP fixtures each received six requests with a fake key. Their 2-case comparison and 1-case holdout produced separate alternative scores and one charge per request. An unsuccessful HTTP request stopped after one send. Both full choice plans fit the input bounds, reserving $0.149338112 together with the message batch.

The offline permission suite, connector Clippy, formatting and the docs build, links and content checks passed. The live test stayed ignored. Paid comparisons require the approved manual run on merged main.
