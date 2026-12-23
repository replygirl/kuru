# Proposal

## Why

A login can receive a valid authorization but lose it because the token exchange inherits the wait for a person. A ChatGPT refresh can also abandon a progressing response after submitting a rotating token. Neither outcome establishes that authentication failed.

## What Changes

- Separate authorization waiting from bounded transfer silence and token publication.
- Apply refresh dispatch authority only to starting requests. Keep the owned worker, caller cancellation, retry rules, one lease and exact outcome checks.
- Document retained silence detection, expiry and desktop lifetime.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` covers native browser, device, rotation and sign-out transfers.

## Impact

Changes isolated connector tests, native authentication and its documentation. No store migration or new credential source.

## Surfaces

- [x] interactive — native login and status
- [ ] deploy
- [x] integration — ChatGPT OAuth
- [ ] agent-behavior
