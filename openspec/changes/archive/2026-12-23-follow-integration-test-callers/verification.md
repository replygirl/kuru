# Verification

## 1. Changed test helpers [critical]

- [x] 1.1 @integration (agent) Run the real Git planner fixtures and compare selections on stacked PR diffs -> The Git fixture failed with only also_changed before the fix and then selected also_changed and through_handler without the second target. All 31 repo_validation tests, tooling lint, formatting and docs checks passed on macOS. The 267c8350b to 4c5629a9d TUI filter grew from 8 to 18 including the missing shell trace (0.73 to 0.96 s), with two worker groups planned in 6.60 s. The worktree filter retained all 309 names. The memory and image replays kept their 556 and 93 names.
- [~] 1.2 @runtime (agent) Inspect the GitHub Actions Ubuntu planner and required gate on this branch -> defer: GitHub Actions starts on the submitted PR. Verify the hosted planner and gate before merge.
