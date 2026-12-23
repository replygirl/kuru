# Verification

## 1. PR workload [critical]

- [x] 1.1 @regression (agent) plan shared inputs, narrow code edits and docs-only fixtures in a real Git tree -> The original plan failed both the Git fixture and the workflow contract. Both passed after the change, covering static-only, file moves, cross-package callers and shared inputs with four to nine owners.
- [x] 1.2 @runtime (agent) replay the actual shared dependency diff and verify runner setup and aggregate gating -> Ran the planner with actual #334 commits 84e40173 and 2c059040. It selected two batches of four on each of Linux, macOS and Windows. The workflow test checks the matrix, one static runner and the aggregate gate. Hosted multi-worker execution awaits the refreshed PR.
- [x] 1.3 @integration (agent) run delivery tests, workflow lint, docs and repository checks -> The delivery suite passed 506 tests with two ignored. Delivery Clippy, shell and workflow lint, format, docs, strict and managed Cospec checks passed.
