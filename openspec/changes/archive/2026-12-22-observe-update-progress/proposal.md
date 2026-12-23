# Proposal

## Why

A source update can exhaust its total build timer while the selected compiler is still reporting work. The release notice fetch can likewise discard a small, steadily arriving manifest and cache an offline failure. A quiet process or transport still needs a way to report a stall.

## What Changes

Observe source command output, pipe closure and owned cleanup progress. Limit release notice read silence. Preserve explicit cancellation, private installation checks and bounded diagnostics.

## Capabilities

### New Capabilities

### Modified Capabilities

- `repository-delivery`: source build and notice progress.

## Impact

Delivery source command execution, the terminal Windows source entrypoint, update notices and the installation guides. No manifest, configuration or dependency changes. The independent Windows replacement protocol is separate.

## Surfaces

- [x] interactive — update diagnostics
- [x] deploy — source update execution
- [x] integration — release manifest reads
- [ ] agent-behavior — no model interaction
