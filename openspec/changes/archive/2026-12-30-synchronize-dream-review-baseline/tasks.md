# Tasks

## 1. Synchronize the revision snapshot

- [x] 1.1 In `apps/kuru-tui/tests/support/dreams.rs` wait for the draft before reading the decision baseline. Verify the native rejection and promotion paths repeatedly with real memory and a PTY, including the unchanged-revision assertions on cancellation and rejection.

## Evidence

- Ubuntu run 52859453915, job 163637224394, observed a changed live head before the decision. The notice write follows the first completed frame and finishes before input is admitted.
- On macOS arm64 all six dream inspection tests passed in a real PTY with isolated Dolt. Both decision paths passed four further paired runs. All original revision, candidate, note and membership checks remain in place.
