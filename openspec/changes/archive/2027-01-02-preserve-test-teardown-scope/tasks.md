# Tasks

## 1. Restore the async fixture contract

- [x] 1.1 Move the imports in `apps/kuru-tui/src/ui/runtime_tests.rs` into the existing cleanup blocks. Verify the TUI guard plus the terminal grant and file recovery tests.
- [x] 1.2 Run the missing-grades accounting test in `packages/kuru-runtime/src/evals/harness/modes/checks.rs` inside the closing scope. Verify the runtime guard, both accounting branches and formatting. The archive commit follows this one.

## Evidence

- The full local TUI library suite identified both imports at the top of the test bodies. The [first PR run](https://github.com/replygirl/kuru/actions/runs/53295940171) also identified the runtime accounting test on Ubuntu, macOS and Windows.
- Rebuilt both libraries with all features and the prepared Dolt supervisor on macOS Arm64. Both cleanup guards and all three affected tests passed, including the two accounting outcomes. The repository code formatting check passed. No guard or assertion changed.
