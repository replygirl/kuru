# Proposal

## Why

An authenticated npm publication needs a repeatable link to the verified release. A runner can stop after publishing one carrier, and npm does not permit replacing that version on retry.

## What Changes

- Check public package identity and existing version metadata before preparing a version commit. Document the trusted publisher and owner steps that public metadata cannot prove.
- Preserve the exact launcher and native carriers prepared alongside the signed candidate. Validate their integrity before granting the npm client any publication attempt.
- Publish through one protected Release job after GitHub publication. Reconcile existing versions by integrity, publish missing platform carriers first and make the stable launcher current only after every carrier matches.
- Exercise the protocol and recovery against an isolated registry. Keep publication out of installation, tests and local development.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-automation` — verified and recoverable publication of the native npm package

## Impact

Extend the existing Release dispatch, package-owned npm tasks, workflow contracts and release documentation. Package ownership and an environment-bound npm trusted publisher are maintainer prerequisites. The runtime, update path, GitHub publishing and approval boundaries stay independent of registry credentials.

## Surfaces

- [ ] interactive — no application change
- [x] deploy — release order and publishing authority
- [x] integration — npm registry checks and OIDC publication
- [ ] agent-behavior — no runtime policy change
