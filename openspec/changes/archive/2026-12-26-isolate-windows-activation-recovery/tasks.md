# Tasks

## 1. Windows activation recovery

- [x] 1.1 Use the extracted ZIP in the recovery success test in `packages/kuru-memory/src/provision/native_tests.rs`. Require a checked refusal under the held cache lock, release the license at the existing observation point, and verify the moved directory, absent source, both exact payloads and reacquisition of the same lock.
- [x] 1.2 Check formatting and Windows-target memory lint. Run the portable extraction and activation cases on macOS and distinguish them from the native Windows recovery check in CI.

## Evidence

The held license, checked refusal, contention, clock and move assertions remain unchanged. `with_asset` derives the executable and license pins directly from `EXE` and `NOTICES`, independently of archive timestamps. The staged CI selector includes `held_descendant_releases_after_checked_no_move_and_activation_recovers`.

Formatting and the memory package’s Windows x64 target lint passed on macOS. The Windows sharing and recovery behavior requires a native CI run.

Nine focused macOS tests passed. They exercised deterministic ZIP writing, the official Windows archive, fixture extraction, mode and payload pins, accepted and refused activation, cache lock contention and two spawn gate checks.
