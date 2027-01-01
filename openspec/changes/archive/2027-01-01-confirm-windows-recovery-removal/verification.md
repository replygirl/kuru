# Verification

## 1. Windows recovery [critical]

- [~] 1.1 @regression (agent) Recover a published installation with a real delete-sharing reader, close the reader during the wait and verify the completed receipt and removed backup -> defer: This macOS host cannot run the native Windows filesystem. Windows-target Clippy compiled the real-handle regression. The previous synchronous recovery returned immediately on uncertain removal, failing the new suspension check. Windows CI must observe completion and a retained terminal receipt after release.
- [~] 1.2 @integration (agent) Refuse deletion, hold the reader until timeout, replace the displaced name or change the installation -> defer: The Windows-only test checks immediate pending status with a non-sharing handle, retention across timeout, an untouched new occupant and a changed installation. macOS cannot execute these Windows sharing semantics. Verify in both native PR jobs.
- [~] 1.3 @e2e (agent) Exercise ordinary and blocked large-image cleanup through the Windows helper and installer -> defer: [Windows Arm64 before this change](https://github.com/replygirl/kuru/actions/runs/53110013186/job/164462076558) failed after the fixture released the blocker. The original log cannot identify the deletion outcome. The test now captures the remaining files and phase on recovery failure. The Windows x64 and Arm64 PR jobs must run the stock PowerShell and large-image scenarios unavailable on macOS.

## 2. Portability

- [x] 2.1 @integration (agent) Check the Windows target and host delivery code, update protocol tests, formatting and guides -> Delivery Clippy passed on macOS and for x86_64-pc-windows-msvc with all targets and features. Three update channel tests and four update trace and interruption tests passed. Workspace formatting, the documentation build, local links and anchors all passed.
