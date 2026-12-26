# Proposal

## Why

A screenshot can already be on the local desktop clipboard. Requiring an intermediate file makes it harder to share the intended pixels and can leave a sensitive file in the project.

## What Changes

- Add F2 in the image panel to read one clipboard image for the current local draft. Keep ordinary paste textual. Let the person review, remove and send a captured image exactly like a selected file.
- Bound native image transfers and route encoded images and system bitmaps through the existing preparation, draft and provider checks. Give a path fallback when a desktop image is unavailable.
- Exercise real clipboard APIs in private fixtures and keep Linux display setup scoped to tests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `interactive-composer` adds a deliberate clipboard image gesture and recovery.
- `content-block-messages` reuses checked image preparation for native bitmap inputs.
- `native-platform` reads the selected desktop image through safe bounded interfaces.
- `repository-delivery` provisions isolated Linux display fixtures for native tests.

## Impact

Native APIs and target-specific Rust dependencies in the platform package, codecs in connectors, the local terminal and tests, Linux verification jobs and documentation. No new configuration, storage schema, network routes or external clipboard programs in the installed application.

## Surfaces

- [x] interactive
- [x] deploy
- [x] integration
- [ ] agent-behavior
