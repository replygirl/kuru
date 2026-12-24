# Verification

## 1. Recover slow downloads [critical]

- [x] 1.1 @integration (agent) Compare all three workflow steps and run repository checks -> The delivery workflow contract test passed against the three checked-in workflows. Tooling lint, the repository rules, cargo fmt and git diff --check passed.
- [x] 1.2 @integration (agent) Exercise the actual run block with disposable package manager fixtures -> Six local shell probes ran the PR block against a disposable source list and simulated package manager. Both supported inputs retained the suite and signed-by settings. Update and install timeouts each recovered once. Two install failures returned 100 and an unknown source stopped with no calls.
- [~] 1.3 @runtime (agent) Inspect the GitHub-hosted Ubuntu PR job with the native secret-store fixture selected -> defer: GitHub job 159095367512 reproduced the slow HTTP mirror timeout. The replacement step needs a new hosted Linux PR worker selecting the native credential fixture. No workflow was dispatched locally.
