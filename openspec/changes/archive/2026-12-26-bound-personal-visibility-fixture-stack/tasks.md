# Tasks

## 1. Bound personal routing test stack use

- [x] 1.1 Divide the two-project routing fixture in `mode_visibility_tests/personal.rs` into smaller phases, compare unoptimized native poll frames before and after and check the runtime test binary for similar outliers.
- [x] 1.2 Retain all visibility, approval and teardown checks. Verify the exact test with real isolated Dolt, run the separate managed-session publication case to completion, and check host runtime lint and formatting.

## Evidence

Windows x64 job 160912029726 overflowed the test thread in `two_projects_require_independent_personal_choices_and_a_live_recipient`. With the runtime test task’s `opt-level=0` setting on macOS arm64, the same exact test passed in 53.86 seconds on the default stack with isolated Dolt. The separate `simultaneous_managed_sessions_share_policy_context_without_raw_history` test finished in 58.15 seconds on that profile. Native Windows verification remains for CI.

The unoptimized test binary had 15 functions with local frame reservations of at least 500 KiB. No single frame in the failing test reached that size. Its timeout body overlapped both the outer fixture and the dream review. The body’s stack reservation measured from `llvm-objdump` fell from 448,640 to 166,880 bytes. The sum for these three nested frames fell from 817,168 to 534,528 bytes, before runtime calls. The two separate project phases and the history check each used at most 211,504 bytes.

`cargo fmt -p kuru-runtime --check` through mise and the host `//packages/kuru-runtime:lint` task passed.
