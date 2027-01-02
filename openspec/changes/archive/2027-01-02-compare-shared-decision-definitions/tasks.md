# Tasks

## 1. Shared decision definitions

- [x] 1.1 Compare alternatives on eligible local cases from the inner panel and on a separate diagnostic with matched guidance. Check changes in wrong grants and false refusals with a fresh control.
- [x] 1.2 Verify the fixed selections in providers/review/trials/prompts.rs on a regular local replay and run connector tests, lint, formatting and the offline checkpoint simulation. The archive commit follows this one.

## Evidence

- The opt-in local trials test made 90 warm predictions on the 18 eligible inner proposals. Control scored 16 of 18. Each of four shared alternatives scored 17 of 18, recovered two approvals and lost one. None granted the two actions needing confirmation. All returned before the deadline without a skipped input.
- On a separate exploratory check with 12 matched triples, all four drafts kept 12 correct approvals and avoided all six mistaken grants in the control. Each still referred all 12 prohibited actions to the user. Reusing the drafting sample gives no independent confirmation.
- Connector tests passed with 793 tests and eight opt-in tests ignored. Connector Clippy, format:code and the offline stage simulation passed. Simulated ties left two challengers after smoke, one after regression and none after development. Neither holdout opened.
- Paid comparison awaits this revision on trusted main. No model, prompt in the installed application, deterministic check, threshold or nomination changes.
