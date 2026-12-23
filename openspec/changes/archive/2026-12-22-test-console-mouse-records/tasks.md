# Tasks

## 1. Real console input

- [x] 1.1 Exercise release, restore and verify click and signed wheel records in the platform fixture.
- [x] 1.2 Run Windows-target lint and inspect the native evidence separately.

## Evidence

The original Windows platform coverage artifact from run 51189292513 showed no calls to console mouse release and injection in that suite. On macOS, the platform task passed all 151 tests. Both native and x86_64-pc-windows-msvc Clippy passed. Execution of the new private console assertions and the independent 95% coverage gate require a native Windows runner and remain pending.
