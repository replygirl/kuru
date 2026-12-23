# Proposal

## Why

On ea3fc4b7 the Ubuntu instrumented CLI measured 134,888,960 bytes after stripping its private copy. That exceeded the 134,217,728 byte release limit in the installation and update acceptance test. Removing duplicate symbol and mapping data does not address growth in the executable code.

## What Changes

- Bound the generated machine code used for native package acceptance with a size-conscious test build. Preserve the fixed bootstrap and updater ceilings, the verified embedded engine, the instrumented child process, overflow checks and source coverage.
- Exercise the same installer and update contract against the affected configuration before merging. Keep the ordinary source build and release profile intact.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The existing packaging and coverage contracts apply.

## Impact

Adjust test build settings, their verification and development documentation. No new native tool, runtime switch, data migration or production size exemption.

## Surfaces

- [ ] interactive
- [x] deploy — native PR and test builds
- [ ] integration
- [ ] agent-behavior
