# Verification

## 1. Native installation

- [x] 1.1 @integration (agent) Validate the installation job and lint all workflows -> Actionlint and the 13 selected native release contract tests passed, including the installation and previous-release update contract. The two opt-in package manager fixtures were excluded. Documentation, formatting and diff checks passed.
- [~] 1.2 @runtime (agent) Observe the full main workflow on GitHub Actions macOS, Windows and Ubuntu runners -> defer: the full native installation jobs run on main. Release candidate acceptance runs separately. Main run 53078600159 passed all four pre-change installation jobs. Check the next full main run after merge.
