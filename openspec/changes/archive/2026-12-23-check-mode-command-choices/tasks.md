# Tasks

## 1. CLI choices

- [x] 1.1 Confirm the existing manual count fails and distinguish each mode input in `apps/kuru-tui/tests/cli.rs`.
- [x] 1.2 Run the help, manual and completion fixtures against the local executable. Check unsupported values, shell answers and absence of private state.
- [x] 1.3 Verify formatting, the changed test's lint and planning records.


## Observations

The previous installed-help test expected one mode choice list and found two. The manual shows one under the global mode flag and one under the target of the modes command. The local executable supplied the four built-ins at both inputs to Bash, Zsh, Fish and PowerShell completion requests. All three focused CLI tests passed on macOS, including unsupported values, a malformed project and the check that help created no private state. The fixture exercised each completion protocol directly. No live provider, native Windows session or coverage run was needed for this test-only correction.


The CLI test target passed Clippy with warnings denied. Repository formatting, strict validation and managed-artifact checks passed.
