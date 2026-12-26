# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Simulate remounts before rollback and retirement with real interrupted seal directories -> macOS real-store tests first failed on simulated remount. All interrupted boundaries now pass with a changed Unix device number before rollback, publication and retirement. The purge replacement, owner and unverified-copy checks also pass. Native Windows execution and a physical reboot were not run locally.
- [x] 1.2 @e2e (agent) Interrupt after enrollment in a terminal and reopen the project -> The new macOS PTY reproduced a project-selection error after Ctrl+C during opening. After retaining the listener, both terminal recovery tests pass, including status 130, a clean reopen, hidden input and terminal restoration. No personal key was used.
- [x] 1.3 @regression (agent) Attempt sealing with an unverified interrupted directory -> The staging test first observed a misleading purge refusal. It now finds the path and preserve-and-inspect guidance, and can still open the untouched directory. All 21 selected memory tests and warnings-denied Clippy for the platform, memory and CLI targets pass.
