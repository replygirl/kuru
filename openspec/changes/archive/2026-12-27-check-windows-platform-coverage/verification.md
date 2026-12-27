# Verification

## 1. PR worker selection

- [x] 1.1 @integration (agent) Run the PR batch loop against isolated Git revisions on macOS -> The new repo_validation test failed on the original workflow and passed after the change. Recorded commands showed exactly one Windows x64 coverage run for a platform edit. Arm, Linux, macOS, a Cargo.lock-only change and the other package kept their ordinary tests. A simulated failure returned 23 with 23/25 lines (92.00%).
- [~] 1.2 @runtime (agent) Observe the GitHub Actions windows-latest PR job, its 95% gate and the Arm worker -> defer: The local branch has no hosted PR run yet. The recording fixture does not exercise native Windows coverage.
- [x] 1.3 @integration (agent) Replay #541 at 42cd8617c with the planner and record the proposed worker commands locally -> The existing platform batch and separate Arm worker routed to the x86_64-pc-windows-msvc package gate and ordinary test dispatcher respectively. A simulated early coverage failure with no report preserved exit 42. Four existing release workflow contract tests passed.
