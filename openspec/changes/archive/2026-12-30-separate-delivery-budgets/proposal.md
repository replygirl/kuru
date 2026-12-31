# Proposal

## Why

An instrumented macOS binary measured 268,549,960 bytes and failed before the
embedded-runtime fixture could make a private copy. Deriving the fixture limit
from the old updater forced Linux and macOS tests to omit source locations.
The same 128 MiB limit restricts new updaters and has shaped the release
profile, even for CPU-intensive local context estimation.

## What Changes

Give private compiler images their own 1 GiB allowance and restore line tables
in app and coverage tests. Give native and shell clients a separate 512 MiB
transfer and expansion limit. Preserve the legacy Windows recovery cutoff.
Keep the next core at 128 MiB so v0.13.1 and older clients can install the
first updater that accepts larger packages. Optimize context sizing within
that budget. Verify the published predecessor and the new installer paths
before increasing the release budget in a subsequent change.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The delivery package owns policy, native updating, signing, release verification,
bootstrap scripts and test packaging. The app fixture, Cargo overrides, CI
profiles and installation and development guides follow those boundaries.
No new dependencies, formats, version selection, secrets or automatic updates.

## Surfaces

- [x] interactive — direct installation and update behavior
- [x] deploy — native test profiles and package size enforcement
- [x] integration — public predecessor, native and shell clients
- [ ] agent-behavior — unchanged
