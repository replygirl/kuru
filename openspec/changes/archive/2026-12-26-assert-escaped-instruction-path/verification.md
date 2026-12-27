# Verification

## 1. Nested consent in plain mode [critical]

- [x] 1.1 @regression (agent) replay the captured ConPTY screen with the original and corrected label plus a changed-source control -> Windows job 160799155593 timed out with the actual review on screen. Replaying its screen in Rust rejected the old label and matched the escaped label. Different file, absent deny choice and missing prompt each failed. The Unix label stayed identical.
- [x] 1.2 @integration (agent) exercise the native plain number-choice test on macOS and check the Windows target -> the exact native plain numbers case passed under a real macOS Arm64 PTY, including approval, nested trust, continuation and cancellation. The Windows x64 windows_terminal Clippy target and formatting passed.
- [~] 1.3 @runtime (agent) run on a Windows ConPTY host -> defer: the local host is macOS. The corrected branch requires the hosted Windows terminal job for native evidence.
