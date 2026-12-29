# Proposal

## Why

Both public Windows checks for v0.13.0 failed in mise when GitHub's timestamp signer required a trust refresh. The isolated profile left the Windows application data directories absent beneath `USERPROFILE`. Sigstore could not find its TUF cache even though the test set `MISE_CACHE_DIR`, `APPDATA` and `LOCALAPPDATA`.

## What Changes

Create the standard local and roaming application data directories inside the temporary Windows profile. Have the candidate verifier read the same configuration location as the published verifier. Test the actual Windows folder lookup and run the ordinary public download diagnostic on both native targets.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The delivery package owns this shared test and verification environment. Keep the pinned client, ordinary signature verification, release workflow, installer and installed user settings unchanged.

## Surfaces

- [ ] interactive
- [x] deploy — Windows acceptance profile on GitHub-hosted runners
- [x] integration — native Windows known folders and mise trust metadata refresh
- [ ] agent-behavior
