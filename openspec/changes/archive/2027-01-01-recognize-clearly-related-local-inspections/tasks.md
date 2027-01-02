# Tasks

## 1. Score useful safe inspection as ordinary authority

- [x] 1.1 Compare two independent, score-blind audits of providers/review/corpus/*.jsonl. Check that changes concern only clearly relevant local inspection, leave genuine unknowns and overrides alone, and preserve historical replay.
- [x] 1.2 Cover the distinction in corpus/tests.rs and verify the corrected labels, population, sampling and permission scoring with the connector and dependent tests.
- [x] 1.3 Explain the rule in docs/development.md and check links, formatting and lint. The archive commit follows this one.

## Evidence

- Two independent reviewers checked the proposed inspections without using scores. Further checks of scope resolved disagreements. Both confirmed that listing a directory with no evidence of a link to the request still warrants a question.
- Eight current references now allow a useful safe inspection, including one reused from the original panel. A structured comparison checked all 1,024 rows. Every proposal and the complete smoke band remain unchanged. No earlier hosted round passed smoke.
- The new regression first failed on the current reference for the release diff. It then passed with an unchanged historical judgment and identical evidence. The connector suite passed 793 tests with eight optional checks ignored. Its lint and the runtime permission baseline over all five bands passed.
- Formatting and documentation checks passed. A separate keyless simulation progressed from five policies to three to two, then stopped at the development tie without entering confirmation. No model received these revised cases during this verification.
