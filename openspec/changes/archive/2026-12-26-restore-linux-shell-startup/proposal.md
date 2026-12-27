# Proposal

## Why

Linux Arm64 job 160845052051 ran the unrestricted control but all six positive restricted shell cases failed. The broker produced no readiness byte and even the cancellation fixture never reached its initial command.

## What Changes

Restore the trusted launch sequence so an ordinary supported unprivileged shell reaches readiness after the policy is active. Preserve refusal before user code on missing host support, failed setup, or changed path identities. Keep the process group, file reservations, network policy and protected descendants under the same checks.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Linux shell setup in `packages/kuru-platform` and its native process fixture. No new user settings, runtime dependencies or profile permissions.

## Surfaces

- [ ] interactive — no interface change
- [ ] deploy — no changes to the runner or production host
- [ ] integration — no new external contract
- [ ] agent-behavior — existing shell policy remains in force
