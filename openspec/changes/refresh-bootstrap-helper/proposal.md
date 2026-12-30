# Proposal

## Why

Windows PowerShell keeps types compiled by Add-Type until the process exits.
An installer retry in the same window can reuse an older helper with a
128 MiB limit and no support for the new recovery fields. Downloading the
latest script alone then fails to select the current implementation.

## What Changes

Give the new bridge its own type identity. Load that type once per
PowerShell process, even if an earlier generation is already present.
Exercise the real retained and current scripts in the same process.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The stock PowerShell bootstrap and its native integration tests only.
No new runtime, downloads, commands, authority, dependencies or receipt
fields. The existing direct-install contract is unchanged.

## Surfaces

- [x] interactive — rerunning the current PowerShell installer
- [ ] deploy — unchanged
- [x] integration — compiled .NET types in a shared PowerShell process
- [ ] agent-behavior — unchanged
