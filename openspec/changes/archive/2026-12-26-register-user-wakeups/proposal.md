# Proposal

## Why

A scheduled conversation needs a way to wake Kuru after the terminal exits. Each supported operating system already provides a scheduler tied to the current user.

## What Changes

Expose one narrow native registration API for an absolute executable and literal argument vector. Register and remove a uniquely identified periodic wake-up using launchd, systemd user timers and Windows Task Scheduler. Cover failure and cleanup with isolated fixtures, and exercise native registration with a harmless job only on hosted CI.

## Capabilities

### New Capabilities

### Modified Capabilities

- `native-platform` — install and remove a per-user periodic trigger.

## Impact

Touches kuru-platform, its tests, native fixture setup where necessary and contributor documentation. Registration is explicitly requested. Personal check-in controls, credentials, contact policy, platform connections and the executable path decision remain with the application. No SQL or protocol changes.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — OS scheduler registration and removal
- [ ] agent-behavior
