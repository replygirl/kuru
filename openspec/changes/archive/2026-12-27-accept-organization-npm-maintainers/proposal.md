# Proposal

## Why

Release asks the public npm registry for `@replygirl/kuru` and then looks for a
maintainer whose personal login is `replygirl`. The scope is an organization.
npm lists its individual maintainers, so the check rejects a valid registration
before the version commit and during publication recovery.

## What Changes

Use the exact public scope and package name to identify the registration.
Ignore personal logins. Exercise the registration-only state and later release
reconciliation. Keep publication bound to the trusted GitHub workflow.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-automation` — make the expected npm scope explicit in the registration check

## Impact

The delivery package's npm metadata check, its isolated publisher tests and
the release operator guide. No change to native packages, installed code,
workflow permissions, secrets or versioning policy.

## Surfaces

- [ ] interactive
- [x] deploy
- [x] integration
- [ ] agent-behavior
