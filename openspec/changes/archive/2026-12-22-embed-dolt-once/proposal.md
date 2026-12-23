# Proposal

## Why

A slice constant can inline the verified Dolt archive into separate compiler
units for verification and provisioning. On macOS arm64 the incremental Kuru
executable contained two complete copies of the 41,170,527-byte archive and
exceeded the existing 192 MiB packaged-runtime fixture limit. An optimized
build also duplicated the archive.

## What Changes

Give the verified bytes one immutable storage location in the memory package.
The existing digest, extraction and size checks stay in force.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the private representation in `packages/kuru-memory/src/catalog.rs`
changes. The selected engine, licenses, public API, installation and update
formats, delivery bounds and dependency graph stay the same.

## Surfaces

- [ ] interactive
- [x] deploy — the executable carries the same embedded runtime once
- [ ] integration
- [ ] agent-behavior
