# Verification

## 1. Observed behavior [critical]

- [x] 1.1 @regression (agent) Read identifiers through retained macOS descriptors and model a second mount of the same volume -> The macOS regression failed on a simulated device change using retained descriptors before the change. It passed afterward, including altered volume, distinct file, mismatched mount and unsupported-volume cases. An actual system reboot was not performed.
- [x] 1.2 @integration (agent) Check recorded trust, permission grants and prompt-source identity -> The core checks, 13 trust cases and 71 CLI trust cases passed on macOS. The unrelated unavailable settings path failure was isolated and corrected separately. The intentionally opt-in subscription case was not run.
- [x] 1.3 @integration (agent) Derive isolated MCP accounts for the checked root, alias and profile, including older keys -> 21 connector cases passed with synthetic stores, including exact legacy logout and account isolation. Host all-target Clippy and docs:check passed. The larger directory handle also required boxing a maintenance permit in a test-only enum. Native CI remains pending.
