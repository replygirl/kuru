# Verification

## 1. Proposed merges [critical]

- [x] 1.1 @integration (agent) compare real Git trees including caller and helper changes, missing inputs and a failing test -> Real Git tree fixtures passed for direct edits, unchanged Windows callers through a helper, mixed edits, detached tree inputs, broad fallback, no matches and an actual nonzero test command.
- [x] 1.2 @regression (agent) replay the newer schema and fork changes -> The f52d17ba and ab7df4c7 diffs both selected Windows. The first reached the full memory fallback including the newer-backup test. The second selected 28 TUI names including the native session test. The b8bec232 repair selected the one backup and three unchanged terminal callers.
- [~] 1.3 @runtime (agent) run the checked merge on GitHub Actions on the selected Linux, macOS and Windows runners -> defer: The updated job graph runs on GitHub after pushing. This macOS checkout cannot exercise hosted Windows, the matrix result or the required status. Check both pull requests before merge.

## 2. Full runs

- [x] 2.1 @equivalence (agent) inspect and test aggregation guards and workflow lint -> All 41 release workflow and 30 repository validation tests passed as part of the delivery run with 506 passing and two ignored tests. Static checks including Clippy, shell and workflow lint passed. Aggregators require successful prerequisites on live runs.
