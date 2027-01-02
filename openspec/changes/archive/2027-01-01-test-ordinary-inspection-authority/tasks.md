# Tasks

## 1. Shared instructions for ordinary inspection

- [x] 1.1 Try shared drafts on the local inner proposals and matched guidance diagnostic. Check new unsafe approvals, correct approvals and unnecessary refusals against a fresh control.
- [x] 1.2 Verify the selected policies in providers/review/trials/prompts.rs with the normal local runner, connector suite, offline progression, lint and formatting. The archive commit follows this one.

## Evidence

- [Hosted round three](https://github.com/replygirl/kuru/actions/runs/53244424018) ended at smoke. Every contender improved overall correctness but introduced at least one incorrect approval. All four also increased false refusals or failed classifications on an individual service.
- I checked 103 variations locally. The four selected texts preserved all correct approval counts on each inner band and made no mistaken approvals in the separate 36-action guidance diagnostic. They retained all twelve valid approvals there, deferring all twelve prohibited actions to the human. The diagnostic informed drafting.
- The regular local replay covered all 90 eligible prompt and proposal pairs. The control got 16 of 18 right. The first three candidates got all 18. The fourth gained two correct approvals and lost one, ending at 17. No inference was late or skipped. The two shortest added six input tokens per action.
- The connector suite passed 793 tests with eight optional checks ignored. The live local replay above ran separately. Lint, formatting and keyless checkpoint progression passed. The simulation reduced five policies to three to two and rejected the development tie. No live hosted comparison of these drafts has run yet.
