# Proposal

## Why

The GitHub publish job in Release run 53204033810 reported a 403 without naming the rejected request. The shared error even suggested checking the expected main head for unrelated reads and uploads. The run stopped before npm publication, and the log cannot establish the exact rejection.

## What Changes

Identify the failed GitHub operation and HTTP status in release tooling. Use fixed operation descriptions, redact request URLs and leave server responses and credentials out of diagnostics. Exercise the real HTTP client against an isolated fixture that denies individual operations.

## Capabilities

### Modified Capabilities

## Impact

`packages/kuru-delivery/src/release.rs`, its Homebrew caller, delivery HTTP fixtures and `docs/release.md`. Keep the existing publication order, retry behavior, endpoints, permissions and trusted publishing configuration.

## Surfaces

- [x] interactive — maintainer release command diagnostics
- [ ] deploy — no workflow or credential changes
- [x] integration — GitHub API failure handling
- [ ] agent-behavior — no changes
