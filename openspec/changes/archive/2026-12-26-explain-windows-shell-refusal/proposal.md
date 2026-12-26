# Proposal

## Why

A request for a restricted Windows shell currently reports only “OS enforcement unavailable”. Its advertised tool description also promises restrictions that the host cannot apply. Hosted native runs found that a private file can be reached through another name and that some protected writes succeed even on a host with process isolation support.

## What Changes

- Explain the Windows refusal in tool descriptions, approval prompts and diagnostics. Keep the selected operation closed until a person explicitly approves one unrestricted attempt where permitted.
- Pin direct and background refusal before launch and preserve ordinary PowerShell behavior.
- Record the observed native results in the existing verification and document the two Windows host outcomes and their limits.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Connector admission, owned shell fixtures, direct terminal requests and documentation. The shell-confinement specification already requires refusal before dispatch with an accurate reason. This correction adds no host policy, credentials, persistent permission, dependency or native ABI.

## Surfaces

- [x] interactive — shell selection, review and command errors
- [ ] deploy — no workflow or runtime topology change
- [ ] integration — no changed native interface
- [x] agent-behavior — advertised shell authority and refusal
