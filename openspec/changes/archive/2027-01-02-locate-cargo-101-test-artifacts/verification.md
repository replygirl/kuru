# Verification

## 1. Test supervisor [critical]

- [x] 1.1 @regression (agent) Run ordinary live runtime tests with the pinned Cargo before and after the lookup fix -> the same ordinary runtime task that reported 559 failures reached 677 passes with all four remaining failures isolated to bounded SQL reads. All four passed with the query correction using the prepared supervisor on Cargo 1.101.0.
- [x] 1.2 @integration (agent) Check direct, legacy and nested profiles and the non-snapshot path -> three focused tests passed with the prepared snapshot opt-in cleared, including real owner retirement, rejection of corrupt snapshot bytes and profile selection for current, legacy, direct and malformed layouts. The local run used a debug build. CI exercises the instrumented one.

## 2. Coverage seed

- [x] 2.1 @regression (agent) Exercise Cargo package directory import and export and the existing flat layout -> the new seed test first transferred zero dependency packages. It now transfers only the expected dependency and refuses every malformed, linked, private, raw profile and workspace fixture. The previous flat-layout tests still pass.
- [x] 2.2 @integration (agent) Check coverage helper behavior and the affected package lint -> all 124 coverage helper tests passed, including receipt checks. The delivery and memory all-target Clippy tasks passed on macOS.

## Local build evidence

With Rust 1.101.0 on Apple Silicon, prefetch created the snapshot under
`target/debug/kuru-test-supervisors`. The initial runtime suite reported
559 failures. An isolated profile test reproduced the lookup of
`build/kuru-runtime/b533c0920162913b/out` instead of `debug`. The same test
passed after the change, including the direct profile, legacy layout,
Windows paths and malformed near matches.

An offline build of kuru-archive produced 43 Cargo artifacts. The coverage
seed transferred 31 dependency directories (63,641,770 bytes), leaving the
workspace member behind. Import into an empty target accepted all 31.
Cargo reported 42 fresh artifacts and rebuilt only kuru-archive.

The LLVM 23.1.8 partition line calculation matched cargo-llvm-cov 0.9.4
exactly across 22 files and 1,629 instantiations. The extra macOS platform-only
run covered 7,917 of 8,509 lines (93.04%). With Rust 1.99.0 and the prior crate
graph, the same task covered 7,967 of 8,539 lines (93.30%). Both fell short
of the 95% standalone threshold applied in CI on Windows x64. The macOS
workspace gate runs on combined coverage in CI.

The full delivery package passed 550 tests with four ignored. The
repository tooling, code formatting and generated-file checks passed.
The memory fixture selected the prepared supervisor, and the complete
runtime rerun passed 681 tests with two ignored.
