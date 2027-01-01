# Tasks

## 1. Shared comparison

- [x] 1.1 Add test inputs to the review formatting code, and in the transport and local reviewer tests verify the current wire controls and identical candidate text. -> Exact completion control and identical candidate fields passed on all tested request shapes. The local frame check passed.
- [x] 1.2 In the review trials tests verify the fixed candidate list, mode, depth, cap, blind boundaries, and stable selection across services. -> Closed inputs, caps, halving, confirmation restrictions and common ordering passed.
- [x] 1.3 In the paired comparison tests reject new hazardous approvals, provider regressions, and premature advances. Check clustered uncertainty and deterministic ranking on known outcomes. -> Synthetic paired tests caught per-service regressions and new unsafe grants despite aggregate improvements. Resampling kept entire families together.

## 2. Local evaluation

- [x] 2.1 Exercise actual local review and the unchanged scope check through an opt-in synthetic trial, checking paired counts and retaining only safe diagnostic output. -> The release build scored all five prompts on 18 eligible inner proposals with the pinned model. The earlier historical test reproduced 10 of 24 correct with no unsafe grants after scope checks. The diagnostic now warms once and separates skipped and late outcomes.
- [x] 2.2 Describe the comparison and local invocation in the evaluation guide and verify the docs, format and connector checks. -> All 771 ordinary connector tests, connector lint, format, the runtime permission evaluation and public docs checks passed.
