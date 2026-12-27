# Verification

## 1. Native owner selection

- [x] 1.1 @integration (agent) Compare mixed Windows edits and ordinary changes with the real planner and runner -> On macOS the c7d542b00 diff added only Arm entries for connectors, delivery and platform. The 4880a8077 diff added only platform on Arm. Plans stayed byte-identical for 85b97620a, cf7fe9978, 8e20864f5 and 542938815. The isolated runner passed the changed Rust filter and selected the full connector owner when the embedded PowerShell changed.
- [~] 1.2 @runtime (agent) Observe a qualifying pull request on GitHub Actions windows-latest and windows-11-arm -> defer: local checks cannot exercise hosted Windows workers or their required gate. The CI-only diff does not select an Arm worker.
