# Proposal

## Why

A [Windows Arm64 run](https://github.com/replygirl/kuru/actions/runs/52180181307/job/161356041719) reported a strict file inspection denial while a receiver and the gateway CLI were running concurrently. The old diagnostic did not identify the subcommand. Live status polling races the receiver's initial reports. A regular report that Windows has already unlinked during a replacement can yield this exact denial before the reader reaches its usual final verification. That prevents the single refresh already intended for displaced reports.

## What Changes

- Identify only a regular file with a nonnegative size that Windows reports as delete-pending with zero links. Keep strict inspection denied with the same error kind and message.
- Let the live status reader discard that snapshot and use its existing one fresh checked read. Retain all lock, identity, link count, privacy, record size and parsing checks.
- Exercise replacement before sizing and after reading, continued churn and rejected objects. Identify the command verb in fixture failures without logging any arguments or input.

## Capabilities

### Modified Capabilities

## Impact

The filesystem error classification in kuru-platform and the status reader and tests in kuru-tui. No new configuration, dependencies, persistent format or authority. Access decisions, credential operations and every other reader keep their current error handling.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
