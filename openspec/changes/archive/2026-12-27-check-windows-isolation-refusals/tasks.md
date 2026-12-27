# Tasks

## 1. Windows negative controls

- [x] 1.1 In `windows/process/appcontainer/tests.rs`, compare a retained ordinary process and a real isolated process. Confirm that token, Job, package and capability mismatches fail while the checked owner can still settle each child.
- [x] 1.2 In the same tests, exercise invalid identity and storage evidence. Verify refusal preserves unrelated files and repeat cleanup succeeds only after the storage path is gone.
- [x] 1.3 In `windows/process/security_probe/fixtures.rs`, verify the restricted descendant cannot write the readiness marker and that the failed startup is reported after a bounded wait. Check the complete package on Windows x64 and the selected tests on Arm64. The archive commit follows this one.

## Evidence

At [`9d1af374b`](https://github.com/replygirl/kuru/commit/9d1af374b50ce20a8696d25886cd7000e64b30a9), [Windows x64](https://github.com/replygirl/kuru/actions/runs/52175981899/job/161342198985) passed the existing 95% package coverage gate with 193 passing tests. [Windows Arm64](https://github.com/replygirl/kuru/actions/runs/52175981899/job/161342198904) passed 8 selected tests without instrumentation. Both jobs ran all four new refusal cases. The ordinary process remained alive after rejected identity checks. After varying the expected capabilities, the original package check still passed. Kuru reported incomplete cleanup when storage remained and left the unrelated marker intact. The restricted descendant exited without creating its readiness marker.

[The first control](https://github.com/replygirl/kuru/actions/runs/52174823536) failed at launch with Windows error 203 on both hosts. Supplying the checked local application data path from the new registration let both tests reach the token assertions.

On macOS, the platform tests passed, including 134 library cases. Formatting and Clippy passed for the host, with Windows x64 and Arm64 also checked by Clippy. The workflow regression exercised the batch with direct and indirect changes and checked failure propagation.
