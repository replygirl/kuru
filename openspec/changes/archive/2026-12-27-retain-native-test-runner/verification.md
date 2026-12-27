# Verification

## 1. Native test dispatch [critical]

- [x] 1.1 @integration (agent) Run Cargo against a tiny offline test crate with the native build setting and a runner -> Cargo 1.99.0 on macOS Arm64 ran both tests with the runner flag before `test` and the native profile flag after it. With both flags after `test` the same crate ran only `kept`, with one case filtered out. The regression also passed in the suite with `--all-targets`.
- [~] 1.2 @runtime (agent) Exercise the combined change on hosted Windows via CI -> defer: the hosted run needs the updated PR commit. On the prior revision [partition 7](https://github.com/replygirl/kuru/actions/runs/52055622859/job/160974737947) and [partition 5](https://github.com/replygirl/kuru/actions/runs/52055622859/job/160974738010) each started 455 app unit tests before hitting the job timeout. Recheck the per-partition test counts, runner ledger and coverage merge on the corrected combined commit.
- [x] 1.3 @regression (agent) Run local orchestration, workflow and tooling checks -> All 123 coverage tests and 42 release workflow tests passed locally. They include the instrumented and ordinary invocations, the Linux profile and the job limits. Host and Windows target Clippy, tooling, formatting and docs checks passed.
