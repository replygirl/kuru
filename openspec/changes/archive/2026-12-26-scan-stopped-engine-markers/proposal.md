# Proposal

## Why

A forced shutdown can leave Dolt's server information file behind after the owned process is reaped and the lifecycle lease is free. The Windows sealing fixture stopped at that filename before scanning for the protected values or checking recovery.

## What Changes

Prove that a read-only byte scan examines the checked server information file and finds a marker. Keep the existing refusal to copy this tree. Do not remove stale files or change production startup and recovery.

## Impact

Only the memory test walker and its contract tests. Continue to require the owned child exit and quiescence before inspection.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
