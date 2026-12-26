# Proposal

## Why

A whitespace-only or non-Unicode environment value can make the doctor report a selected API route as healthy even though its connector cannot use that key. Local status in the CLI and terminal can also disagree with each other or with the doctor.

## What Changes

Check the selected, authorized key through the connector's local availability rules for `kuru doctor`, `kuru auth` and `/auth`. Retain the same fixed diagnostic codes, account separation, workspace approval and keyless handling. Keep variable names and contents private.

## Capabilities

### Modified Capabilities

## Impact

Touches API-key presence observation, the three local status displays, synthetic command fixtures and guidance. No storage, login, provider protocol or JSON shape changes.

## Surfaces

- [x] interactive — terminal and command-line status
- [ ] deploy — no runtime topology change
- [ ] integration — no external request or schema change
- [ ] agent-behavior — no inference behavior change
