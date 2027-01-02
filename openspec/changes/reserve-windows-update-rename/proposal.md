# Proposal

## Why

[Windows Arm64 CI](https://github.com/replygirl/kuru/actions/runs/53337854573/job/165184004266)
recorded OS error 32 at the first move of the running image. The recovery
fixture reached a durable prepared receipt but could not reach its actual
interruption point. Both the fixture and the trusted update helper request
rename access only when issuing that move. A reader denying delete sharing
can therefore turn temporary contention into an uncertain publication.

## What Changes

- Reserve delete sharing on the exact installed file before the first move,
  within the existing installation lease. Bound any wait for an incompatible
  reader and acquire no new authority over another file.
- Keep the reservation through verification and a single rename. Fail closed
  on a persistent blocker, changed evidence or other error. Keep the original
  move reconciliation and the real interruption and recovery tests.
- Exercise real Windows file handles and document the wait and failure mode.

## Capabilities

### Modified Capabilities

The verified installation and update requirements already cover identity,
durability and recovery. The fix changes how the implementation prepares
that transition.

## Impact

Windows filesystem access in kuru-platform, the first Windows executable
move and native tests in kuru-delivery, and the installation guide. No
workflow, credentials, dependency, update protocol or receipt changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Windows file access and sharing
- [ ] agent-behavior
