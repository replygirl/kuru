# Proposal

## Why

On a stock unprivileged Linux runner the first ordinary `cat visible AGENTS.md` in the platform proof fails before opening either file. Multicall coreutils consults its current executable through `/proc/self/exe` at startup. The filter rejects both link query system calls, so the command never reaches the protected path checks.

## What Changes

Answer the exact current-executable query using the requesting task and its live notification. Preserve the existing cat, descendant, reserved path and network checks. Add direct control cases for the self lookup and denied private, alias and foreign links.

## Capabilities

### Modified Capabilities

## Impact

Only the Linux native test-support implementation in `kuru-platform` and its Linux process fixtures change. The existing isolated Linux restriction proof already requires ordinary reads and private path denials. No application capability, host setup, dependency or kernel policy change follows.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
