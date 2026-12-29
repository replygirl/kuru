# Proposal

## Why

During 0.13.1 publication, npm listed the correct Windows x64 version and integrity about five minutes before its public tarball became downloadable from the verification host. A clean install could finish successfully while omitting the optional binary. Users following the new launcher tag could therefore end up without a working executable.

## What Changes

Verify that all five anonymous native downloads match the prepared archives before publishing the launcher. Check the launcher download before reporting success. Retry temporary unavailability with bounded reads, stop on conflicting evidence and repeat these checks on recovery without repeating successful uploads.

## Capabilities

### New Capabilities

### Modified Capabilities

- `release-automation` requires public tarball verification during npm reconciliation.

## Impact

The delivery package's publisher, its loopback registry tests and the npm recovery guide change. A successful run reads each published archive once from npm. No launcher, package format, trust or workflow permission changes.

## Surfaces

- [ ] interactive
- [x] deploy
- [x] integration
- [ ] agent-behavior
