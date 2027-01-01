# Confirm displaced image removal during Windows installer recovery

## Why

[Windows Arm64 CI](https://github.com/replygirl/kuru/actions/runs/53110013186/job/164462076558) retained a pending receipt even after the large-image fixture released its lock and invoked the installer. The log cannot distinguish a rejected deletion from delayed disappearance. The recovery helper currently treats either case as a permanent hold on its first check, even though the ordinary post-exit helper already handles delayed disappearance.

## What Changes

Use the existing bounded disappearance check when the trusted Windows recovery helper gets an uncertain removal. Refused deletion, different occupants, changed installations and persistent denial keep their existing protections. Retain the completed receipt for the installer to verify.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Windows delivery helper, native filesystem regression and installation and verification guides. No protocol, receipt schema, binary distribution or dependency changes.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
