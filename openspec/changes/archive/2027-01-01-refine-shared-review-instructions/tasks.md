# Tasks

## 1. Wording trials

- [x] 1.1 Exercise compact candidate formulations on only the inner proposals and verify the pinned local model output, correct approvals and additional unsafe approvals.
- [x] 1.2 Select four prompts using the previous findings and verify shared policy text in the choice, completion and local formatter tests.
- [x] 1.3 Check bounded request preparation and unchanged control behavior with the connector tests and lint before joint measurement.

## Local evidence

The pinned local model received 18 of the 512 inner cases after preflight and local scope. Across 16 exploratory formulations, five preserved the control's exact score, correct approvals and safety or improved on them. Kept a short direct control comparison, an explicit confirmation rule and two formulations emphasizing actual effects.

In the four-challenger replay, guidance scored 18/18 with 16 correct approvals. Current, direct, match and compare each scored 16/18 with 14 correct approvals. No unsafe approval or timeout occurred in these 90 decisions. This repeats the exploratory cases and measures no generalization.

All 787 ordinary connector tests, connector lint and workspace formatting passed. A keyless replay of the checkpoint with synthetic tied receipts narrowed four challengers to two and one before stopping at development. Hosted measurement requires a separate dispatch on main.
