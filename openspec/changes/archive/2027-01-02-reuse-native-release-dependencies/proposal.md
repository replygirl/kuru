# Proposal

## Why

Release run 52919305956 spent over 20 minutes compiling the Windows x64 offline runtime test and another 12 minutes compiling the staged npm test. Main CI already prepares matching Cargo dependencies on these runners.

## What Changes

- Use the existing pinned Rust cache action in `.github/workflows/release.yml` for native builds and staged checks. Restore only from matching main runner caches. Keep the fixed Ubuntu x64 build apart from the rolling CI image.
- Keep verification inputs outside Cargo caches. Check runner labels, Cargo settings, read-only access and candidate identity in delivery workflow tests. Explain the policy in the release guide.

## Impact

Preserve every build, signing boundary, staged test and promotion requirement. Keep release outputs and the private Dolt and speech mirrors out of cache writes. No new permissions, CI producers or release steps that can publish.

## Surfaces

- [ ] interactive — no command changes
- [x] deploy — native Release runners
- [x] integration — read existing main CI dependency caches
- [ ] agent-behavior — no changes
