# Tasks

## 1. Bound the composed storage fixture

- [x] 1.1 Reduce the overlapping harness lifetimes in `mode_memory_tests/authored/composition.rs` and compare local debug frame sizes with the original build.
- [x] 1.2 Preserve both storage choices and their dream, undo, note and receipt assertions. Run the exact real-memory test on the default stack, format the file and check runtime lint.

## 2. Bound the Dialogical lifecycle fixture

- [x] 2.1 Separate the large phases in `tests/builtins/new_modes.rs`, compare debug frame sizes before and after and check neighboring fixtures for comparable pressure.
- [x] 2.2 Keep the coalition, attribution, privacy, undo and restore checks intact. Run the exact Dialogical test with real memory on the default stack, format the file and check runtime lint.

## Evidence

Windows x64 jobs 160867466772 and 160868254146 reported overflows in the composed storage and Dialogical tests respectively. Both exact cases passed on macOS arm64 with the default stack, real isolated Dolt, the prepared supervisor and one test thread. The runtime package format and host Clippy checks passed with warnings denied. Native Windows execution remains for CI.

In the unoptimized macOS test binary, `llvm-objdump` showed the `exercise_storage` poll frame falling from 580,464 to 107,184 bytes and `dialogical_lifecycle` from 633,360 to 217,184 bytes. The largest extracted phase used 198,064 bytes in storage and 182,928 bytes in Dialogical. These are individual local frames. Caller and callee frames still overlap. A neighboring five-open composition test had a similarly large frame but no reported failure and was left unchanged.
