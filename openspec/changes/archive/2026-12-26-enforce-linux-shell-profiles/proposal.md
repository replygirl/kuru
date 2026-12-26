## Why

An approved shell currently has the same access as its caller on Linux. Selecting a restrictive profile refuses the call even on hosts where kernel policies can protect ordinary commands. The isolated native fixture now has evidence of that narrower path on a hosted Linux x86-64 worker.

## What Changes

- Route the existing restrictive profiles through the owned native process group and Linux launch policy for x86-64 and Arm64. Unrestricted remains the default.
- Share the existing terminal, foreground, worker and background policy. Require proof of installation before showing the job as running. Preserve one-use decisions, uncertainty on interruption and cleanup.
- Let the application and embedding sample dispatch the exact running executable before runtime startup. An embedding that does not opt in cannot start a restricted child on Linux.
- Explain the host requirements and compatibility limits including ordinary fork, thread-dependent programs, approved directories, private state and network destinations.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shell-confinement` — apply the existing profile choices to supported Linux commands and their descendants.
- `rust-host` — expose early host dispatch with safe refusal when absent.

## Impact

The work affects kuru-platform Linux process creation and tests, kuru-connectors shell admission, the executable and its Rust embedding boundary, operational documentation and native acceptance. It uses the pinned kernel interfaces from the isolated proof. It does not modify kernel or desktop settings, add an installed helper, change Windows enforcement, grant authority to hooks or MCP, or change storage or protocol versions.

## Surfaces

- [x] interactive
- [x] deploy
- [x] integration
- [x] agent-behavior
