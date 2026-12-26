# Tasks

## 1. Exercise terminal ownership

- [x] 1.1 Add Unix foreground and child modes to the process fixture and verify exit status, group identity, mode restoration, stop handling and signal mask in the private terminal.
- [x] 1.2 Drive the fixture in tests/unix_attached.rs with a bounded wait and drained output. Verify via the native platform coverage task and lint. The archive commit follows this one

## Evidence

The dedicated PTY test and all 157 platform tests passed on macOS. The child reported a separate foreground group and exit status 17 after resuming from SIGTTIN. The owner rejected SIGSTOP, restored its group, terminal flags and SIGTTOU mask and ran a fresh child. Standalone coverage reached 6,457 of 6,788 lines (95.12%). Host and Windows x64 and Arm64 lint passed. Native Linux execution remains with CI.
