# Check upstream evidence during a Dolt pin refresh

## Why

The compressed size and digest identify a proposed Dolt archive exactly. They cannot tell a maintainer whether upstream signed those bytes, whether the signature matches the producer, or whether evidence retrieval failed.

## What Changes

- Add an explicit maintainer task to compare each proposed upstream archive with its release entry and check for signatures and GitHub artifact attestations.
- Require applicable evidence to verify against the selected upstream source before accepting a refresh. Report a successful search that found none separately from an unavailable search.
- Describe the review procedure and capture the resulting receipt alongside pin changes. Keep installation, normal builds and the release workflow independent of this lookup.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `embedded-runtime` gains upstream evidence checks during a maintainer refresh of the pinned Dolt archives.

## Impact

The memory package owns the task and existing manifest. The delivery helper, its offline fixtures, the development guide and the repository pin-refresh policy change. No runtime dependencies, keys, workflow jobs, storage migrations or changes to the checked-in pins are needed.

## Surfaces

- [x] interactive — explicit pin-refresh command and diagnostics
- [ ] deploy — release automation and publishing
- [x] integration — GitHub CLI public metadata and attestation verification
- [ ] agent-behavior — prompts, tools, model routing, or agent output shape
