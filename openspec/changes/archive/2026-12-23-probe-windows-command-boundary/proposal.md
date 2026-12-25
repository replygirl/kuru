# Exercise native Windows process restrictions

## Why

An owned Job handles descendant cleanup. File, credential and network restrictions must survive the same native launch and inherited handles, including on Windows Arm64. Windows builds differ in their process security environment support, so a real host probe needs to distinguish an unsupported capability from enforceable restrictions before the shell can rely on them.

## What Changes

- Add a test-only Windows process security environment to the existing platform launch boundary. Require verified OS support before launching stock Windows PowerShell with explicit standard handles and atomic Job assignment.
- Probe an isolated fixture workspace, private records, named pipes and loopback from the shell and a descendant. Check ordinary module loading, controlled writes and cancellation as well as refusal before execution.
- Keep the probe outside product configuration, shell dispatch, supported platform claims and installer behavior. Assess unresolved dynamic path exclusions explicitly.

## Capabilities

### New Capabilities

### Modified Capabilities

- `native-platform` gains a Windows-only confinement proof alongside its checked process and lifetime fixtures.

## Impact

Affects kuru-platform's audited Windows interop, optional test dependencies, fixture programs and tests. No application route, workspace permissions, real account, daemon or installed helper changes.

## Surfaces

- [ ] interactive — user commands or visible application behavior
- [ ] deploy — build publication or installation
- [x] integration — Windows process security environment and stock PowerShell fixture
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
