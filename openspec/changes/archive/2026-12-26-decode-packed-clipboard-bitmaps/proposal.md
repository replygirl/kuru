# Proposal

## Why

The Windows clipboard scaling test failed while decoding a packed bitmap with masks in the extended header. A second mask offset would skip the first three pixels in each such 32-bit transfer.

## What Changes

- Exercise the packed bitmap in a portable regression.
- Normalize the header for the existing bounded decoder without allowing BMP uploads or retrieving live clipboard data.

## Capabilities

### Modified Capabilities

## Impact

`kuru-connectors` owns private clipboard decoding and its synthetic tests. There is no new format at the file boundary or change to platform acquisition.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
