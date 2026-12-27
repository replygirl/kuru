# Tasks

## 1. Native shell launch prerequisites

- [x] 1.1 In `packages/kuru-platform/tests/windows_commands.rs` assert both Windows system directory spellings pass and relative, UNC and device forms fail. Verify the target compiles under both Windows lints.
- [x] 1.2 In the same target exercise every lifetime outside the owned Job and assert invalid input with no registration. Run formatting, Windows lints and the test selection check. The archive commit follows this one

## Evidence

The platform format check, host Clippy and both Windows cross-target lints passed. The PR test selector included both test names for the test-only diff and the complete feature diff against 5fdf553dc. Native Windows execution requires the hosted PR checks. The macOS cross-compilation does not run these tests.
