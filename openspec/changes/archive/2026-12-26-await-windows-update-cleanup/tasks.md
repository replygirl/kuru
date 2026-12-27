# Tasks

## 1. Windows cleanup evidence

- [x] 1.1 In `packages/kuru-delivery/tests/windows_update.rs`, check the post-exit cleanup trace on both large-local paths and diagnose a retained receipt without weakening the success or blocked assertions. Verify the control flow against the real Job wait, check formatting and Windows-target Clippy, and record the native test requirement.

## Evidence

Windows ARM64 job `160920317802` reported an unexpected receipt in the
unblocked case. Its captured trace included `cleanup_after_parent_exit` at
3724 ms and `complete` at 4083 ms. The fixture's default owned Job includes
the trusted helper, and `NativeChild::wait` requires zero active members. No
additional wait is needed in this test or the parent-loss test. The blocked
case still holds the displaced image through both identity checks.

Package formatting, diff whitespace and Clippy for the `windows_update`
fixture targeting `x86_64-pc-windows-msvc` passed. This macOS host cannot
execute the native Windows helper or PowerShell recovery. Both cases still
need native Windows verification.
