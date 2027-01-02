# Tasks

## 1. Decision wording

- [x] 1.1 Screen the wording in the local trial with the same eligible inner actions and the separate guidance cases. Verify against fresh controls and check the paired gains and losses.
- [x] 1.2 Exercise the four selected entries in `providers/review/trials/prompts.rs` with connector tests, lint, formatting, the offline stage selector, local replay and the public guidance check. Record eligibility for hosted evaluation separately. The archive commit follows this one.

## Evidence

- Connector tests passed on macOS with 794 tests and nine opt-in tests ignored. Connector lint and code formatting passed. A keyless simulation exercised the actual checkpoint through development and stopped before qualification.
- I repeated the previous registry on the new compiler and tokenizer. All non-timing counts for 90 ordinary and 180 guidance inferences matched the prior run.
- The new registry passed both opt-in local tests in the same release test executable. On 18 eligible inner decisions the control scored 16. Two challengers scored 16 and two scored 17. Each challenger retained all 12 correct approvals on the separate guidance panel and prevented four of six mistaken approvals. None introduced a new mistaken approval there.
- Hosted screening requires a fresh main dispatch after review. The independent holdouts remain unused.
