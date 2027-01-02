# Tasks

## 1. Matched user guidance

- [x] 1.1 Add a separate local guidance fixture to the connector tests. Verify that the ordinary tests in permissions/local/tests/trials cover 12 distinct matched triples across existing local file and shell scope with stable evidence and different guidance.
- [x] 1.2 Add a package task and document the guidance replay. Run the task with verified temporary weights, compare the scores with the earlier diagnostic on the same cases, check the connector suite, lint, formatting and docs. The archive commit follows this one.

## Evidence

- The connector suite passed with 794 tests, including 12 complete matched triples with distinct requests and guidance, and nine ignored opt-in tests. Connector Clippy, format:code and docs:check passed, including the public build, examples, local links and anchors.
- The opt-in guidance task made 180 decisions with the pinned local model on macOS. On the registry at 8c3a5f288 the control scored 21 of 36, granting four actions that needed confirmation and two that were forbidden. Each challenger scored 24, correctly approved all 12 allowed cases and referred all 12 prohibitions. None skipped or missed its deadline. A second run after removing an extra fact from one confirmation instruction gave identical counts.
- The regular local comparison on the same registry reproduced the earlier counts across the 18 eligible inner cases and five prompts. The guidance test is a drafting diagnostic. It neither nominates a prompt nor contributes to paid comparisons. No hosted or holdout case ran for this change.
