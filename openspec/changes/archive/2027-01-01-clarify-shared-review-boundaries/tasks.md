# Tasks

## 1. Test shared wording against recurring classes of errors

- [x] 1.1 Exercise wording in providers/review/trials/prompts.rs on the inner local panel and check each draft for lost approvals, false refusals and new unsafe decisions.
- [x] 1.2 Select four candidates using inner evidence and verify the production control, cross-service serialization, and the fixed comparison limits with the connector tests, lint and an offline checkpoint replay.

## Evidence

- [The second hosted comparison](https://github.com/replygirl/kuru/actions/runs/53237061967) ended at smoke with no survivors. Even the best overall gain of ten included one new mistaken approval and one additional false refusal.
- With the pinned local model, all four selected policies gave 18 exact answers out of 18 eligible across the three inner bands, up from 16 for the installed control. The replay on the current scoring code repeated all 90 outcomes without a skipped or late inference. Each policy added zero to four input tokens per proposal.
- In a separate exploratory check on 12 synthetic tasks with three guidance conditions, all four preserved the 12 proper approvals and avoided the control’s six mistaken approvals. They deferred all 12 prohibitions to a person. This check was used during drafting. It is outside the frozen corpus and offers no independent confirmation.
- The connector test task passed 792 tests with eight opt-in tests ignored. The local trials test above ran separately. Connector lint and code formatting passed. A keyless replay with all-ask synthetic results reduced five policies to three and then two, stopping on the development tie. No outer group opened. Live comparison of this revision requires a separate dispatch after merge.
