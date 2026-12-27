# Verification

## 1. Windows reservations before creation [critical]

- [~] 1.1 @regression (agent) Query absent private and user configuration directories with mixed spelling on Windows -> defer: the local host is macOS. The PR selector includes `windows_reserves_mixed_case_names_before_creation`, which requires both mixed-case aliases to stay excluded while sibling and ancestor paths remain available. Native Windows execution is pending.
- [x] 1.2 @integration (agent) Check the platform tests and native helper with Clippy for x64 and Arm64 Windows -> Both `//packages/kuru-platform:lint:windows` and `//packages/kuru-platform:lint:windows-arm64` passed on macOS with all targets and features.

## 2. Existing reservations

- [x] 2.1 @integration (agent) Run the directory exclusion tests on the local host -> All six `fs::exclusion::tests` passed on macOS, including linked roots, replacement, absent paths and retained identities. Platform formatting and host Clippy passed.
