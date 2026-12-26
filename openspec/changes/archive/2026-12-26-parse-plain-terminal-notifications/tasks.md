# Tasks

## 1. Verify fixture ownership

- [x] 1.1 Exercise the real plain terminal approval and focus cases. Prove title terminators do not count and a standalone bell does. Check formatting and lint.
  PR #497 job 160745632757 showed the native path and counted two title terminators. Both original plain cases, the full-screen focus case and the new parser check passed on macOS. Host and Windows terminal Clippy passed. An unrelated provider-port change in the later settings matrix required separate fixture work. The native Windows run remains for CI.
