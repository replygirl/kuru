# Proposal

## Why

The native Windows bootstrap recovery test lost its child's error on an early stdout EOF in [ARM64 CI](https://github.com/replygirl/kuru/actions/runs/52458772468/job/162283121132). [An earlier run](https://github.com/replygirl/kuru/actions/runs/52354280164/job/161930939813) reached the final installation, but stock PowerShell hid the captured file move error inside a nested exception. Neither output identifies the underlying fault. The test executable also reads its entire image to check a short suffix before it even knows whether execution tracking is active.

## What Changes

- Capture the native fixture's bounded diagnostics alongside its readiness checkpoint and report early failures after cleanup.
- Retain the Windows error code for a failed executable move in the visible installer diagnostic alongside its reconciled outcome.
- Check the fixture's candidate marker with a bounded suffix read only when requested. Keep the oversized native executable, exact identity checks, real rollback and final install.
- Exercise both failure paths and the full recovery on Windows. Use temporary PR-only diagnostics if needed for repeated native trials. Remove any temporary job before merging.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Windows bootstrap in `packages/kuru-delivery/support/install.ps1`, its native tests and test support, and Windows installation troubleshooting in `docs/install.md`. No change to the receipt format, validation limits, authentication, publication rules, time budgets or release workflow.

## Surfaces

- [x] interactive — Windows installer failure output
- [x] deploy — temporary read-only PR diagnostic if needed
- [ ] integration — third-party contract
- [ ] agent-behavior — model behavior
