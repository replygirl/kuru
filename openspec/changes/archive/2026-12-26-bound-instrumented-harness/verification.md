# Verification

## 1. Native installation [critical]

- [x] 1.1 @regression (agent) exercise the actual packaged install and update that failed before accepting the compiler image on Ubuntu -> Ubuntu job 160868200686 rejected a 271,621,672-byte instrumented executable. On macOS Arm64, all ten embedded_runtime cases passed after the change, including packaged_install_and_update_preserve_complete_offline_memory. The private copy was 175,901,000 bytes. Direct and updated offline sessions survived compiler reinstall, with warm first launches of 1,764 ms and 1,808 ms. The fixture checked the nonempty compiler profile.
- [x] 1.2 @benchmark (agent) compare instrumented executable sizes and incremental build times for the same checkout and Cargo features -> With pinned cargo-llvm-cov instrumentation, test debuginfo off and the same checkout and features on macOS Arm64, the raw executable fell from 241,781,824 to 233,211,440 bytes. The baseline took 17 min 08 s with cold dependencies. Recompiling and linking the change took 2 min 26 s. A separate uninstrumented trial with the later gateway and provider work measured 235,439,456 bytes before, 226,939,872 at level 1 and 225,945,968 with size optimization. With warm dependencies, changing to level 1 cost 2 min 46 s and switching to size cost 2 min 51 s. These are local observations, not estimates of Ubuntu timings.
- [x] 1.3 @integration (agent) test the private input bound, documentation, lockfile and changed-package planning -> The exact bounded-snapshot test passed and the copy limit is unchanged. Both focused package tests for transactional repair and addressed-turn authority passed through the unoptimized package task. The locked offline metadata check, TOML formatting and docs check passed. The proposed tree selected all three hosts with shared coverage and the app test worker. Cargo.lock is unchanged.

## 2. Hosted comparison

- [~] 2.1 @e2e (agent) re-run the affected Linux app selection on the actual Ubuntu runner after pushing -> defer: the Ubuntu x86-64 action runs on the pushed revision. Check the actual raw compiler input, instrumented install and offline update on that worker before merge.
