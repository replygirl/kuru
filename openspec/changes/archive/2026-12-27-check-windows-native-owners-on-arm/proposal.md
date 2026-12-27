# Proposal

## Why

A change to a Windows connector or its tests can reach pull request CI on
Windows x64 while its native Arm behavior waits for the full run on main.
The existing Arm worker only selects the platform package.

## What Changes

- Use Windows source and test paths in `packages/kuru-delivery/support/pr-checks.sh`
  to include each eligible owner once on Windows on Arm. Keep the dedicated
  platform batch and the existing owner test filters.
- In `.github/workflows/pull-request.yml`, provide the pinned fixture tools
  to owners that need them. Exercise the plan, selection and job contract
  in delivery tests and describe the boundary in `docs/development.md`.

## Impact

Only packages with existing native Arm test inputs participate. The memory,
runtime and app tests need the verified Windows Arm Dolt build on main.
The required gate, permissions, main and release workflows stay unchanged.

## Surfaces

- [ ] interactive
- [x] deploy
- [ ] integration
- [ ] agent-behavior
