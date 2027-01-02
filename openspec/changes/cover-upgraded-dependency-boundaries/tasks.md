# Tasks

## 1. Exercise dependency boundaries

- [x] 1.1 Exercise delivery and native boundary failures using isolated fixtures and verify the exact diagnostics and preserved state in the relevant delivery and platform suites.
- [x] 1.2 Cover store, service and session errors in memory and runtime tests and verify rejection, cleanup and recovery against the pinned engine.
- [x] 1.3 Cover input, provider, permission and user-interface failures in the affected app and package test modules and verify results using fake credentials and offline fixtures.
- [x] 1.4 Replace the flat admission deadline in `kuru-runtime/src/review_tests.rs` with the existing bounded progress wait after the Windows on Arm failure. Confirm direct and peer cancellation still require the PID, safe pending preview, cleanup and exact settlement.

## 2. Integration

- [x] 2.1 Check the affected suites and lint with the upgraded toolchain, compare mapped line coverage against the first post-upgrade reports and record remaining hosted checks. The archive commit follows this one.

## Evidence

- Ran 94 selected tests with Rust 1.101.0 and cargo-llvm-cov 0.9.4 on macOS Arm64 across eight workspace members. All selected cases passed, including both cancellation scenarios, an attached terminal, service and memory fixtures, a real SQLx prepared query on one retained connection, file recovery, provider and permission checks, and offline delivery verification. The first search fixture dropped its raw store without registering its server. It passed after registration with the existing teardown scope.
- Compared the targeted line export against missed groups in the [Ubuntu](https://github.com/replygirl/kuru/actions/runs/53279770449/job/165011200209) and [Windows x64](https://github.com/replygirl/kuru/actions/runs/53279770449/job/165019731960) receipts. The original shortfalls were 891 and 1,709 lines. Local hits included previously missed release verification, terminal dispatch and store recovery paths. The local export warned of 12 mismatched functions. A subset on a different OS cannot establish the hosted percentages.
- The complete workspace passed host and Windows x64 target Clippy, plus the repository and tooling checks. Broader native package suites run separately.
- The native Windows console path, Windows Arm cancellation under load, macOS profile sizes and per-OS coverage results require the full workflow on main or a merge group. Kept the existing per-OS 95% gate and all instrumented sources. No live credentials or paid inference were used.
