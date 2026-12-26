# Tasks

## 1. Test the existing behavior

- [x] 1.1 Replace the final one-shot deletion in `mise_acceptance.rs` and verify it can complete after a held handle closes. Keep the offline installation acceptance as an end-to-end check.
- [x] 1.2 Exercise an exhausted hold and confirm teardown reports it while retaining the fixture. Check formatting and compile the Windows tests where available.

## Observed checks

The Windows x64 `windows_mise` target passed Clippy with all features and warnings denied. Formatting, `git diff --check` and the delivery test `launch_bounds_take_their_recorded_derivations` passed on macOS. File sharing semantics and the full offline install are Windows-only and run in native CI.
