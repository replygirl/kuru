# Tasks

## 1. Compare focused changes

- [x] 1.1 In review/trials and permissions/local/tests/trials, test shared prompt selection against user evidence, including an unchanged local frame and a changed frame.
- [x] 1.2 In review/choices/eval and its tests, verify paired control reuse on identical inputs, checked ordering, missing decisions, honest request counts and intact promotion rules with fixture services.
- [x] 1.3 In review/trials/prompts.rs, freeze a shared candidate set after local comparisons and verify distinct framing, the unchanged control, and opt-in diagnostics with the installed model.

## 2. Record the experiment

- [x] 2.1 Document control reuse in contributor guidance, verify the connector checks and record their results before the hosted comparison. The archive commit follows this one.

## Evidence

- Connector lint and all 815 ordinary tests passed with nine opt-in tests skipped. The HTTP fixtures covered control-only rows, rotated comparisons, missing measurements, late answers, shuffled batch results and follow-up charges. The site build, links and content checks passed.
- Ran the two opt-in comparison tasks with the pinned CPU reviewer. The three inner bands had 18 locally eligible actions. On each challenger two needed their own review and 16 inherited the fresh baseline. The compact instruction and control both classified 16 of 18 correctly. No late or skipped local decisions.
- The 36 matched guidance examples produced 21 correct decisions and 6 erroneous approvals under both the compact instruction and the installed control. A separate local practice screen reproduced all 86 guided decisions with matching input token counts. The other three drafts each introduced at least one safety or usability regression in practice. Only the compact version is intended for the next hosted comparison.
- Hosted comparison requires a trusted main revision. This test change authorizes no nomination and opens no outer band.
