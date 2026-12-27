# Tasks

## 1. Windows negative controls

- [ ] 1.1 In `windows/process/appcontainer/tests.rs`, compare a retained ordinary process and a real isolated process. Confirm that token, Job, package and capability mismatches fail while the checked owner can still settle each child.
- [ ] 1.2 In the same tests, exercise invalid identity and storage evidence. Verify refusal preserves unrelated files and repeat cleanup succeeds only after the storage path is gone.
- [ ] 1.3 In `windows/process/security_probe/fixtures.rs`, verify the restricted descendant cannot write the readiness marker and that the failed startup is reported after a bounded wait. Check the complete package on Windows x64 and the selected tests on Arm64. The archive commit follows this one.
