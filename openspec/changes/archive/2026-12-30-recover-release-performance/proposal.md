# Proposal

## Why

A release optimized to fit the oldest updater takes about 636 ms for the
in-memory speech check on Apple silicon. The same sources and local models
with ordinary speed optimization take about 180 ms. The larger image fails
the original inventory check and clients through v0.13.1 cannot read it.
Current installation guidance assumes that three archive members alone
suffice for compatibility.

## What Changes

Restore a speed-oriented Cargo release profile and allow a core of up to
256 MiB compressed and expanded. Enforce the existing compressed npm limit
before publishing. Preserve the v0.14.0 transition release and require it
to be public before merging this profile. Verify that old readers still
handle small cores, that rejection of an oversized core preserves the
installation and that the documented path installs the larger release
with matching shell support.

## Capabilities

### New Capabilities

### Modified Capabilities

- `repository-delivery` — preserve older readers' verified upgrade route across the expanded size boundary.
- `public-documentation` — explain how to update directly or through the compatible intermediate release.

## Impact

Cargo release optimization, delivery packaging, native upgrade and offline
fixtures, and installation and release guides. No changes to model weights,
message selection, the native predecessor gate, network authority, the
development profile, the installed-client ceiling or the package format.

## Surfaces

- [x] interactive — local speech and installation
- [x] deploy — archive and npm preparation
- [x] integration — older updaters, shell support and staged acceptance
- [ ] agent-behavior — unchanged
