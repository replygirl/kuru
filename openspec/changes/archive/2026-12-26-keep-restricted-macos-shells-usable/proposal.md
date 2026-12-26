# Proposal

## Why

Ordinary system programs can receive permission diagnostics before doing their work. A restricted shell may be unable to stop its child. A leftover symlink can prevent scratch cleanup, and path spelling can make a policy differ from the selected boundary.

## What Changes

Check native macOS launches with both network settings, stop children within their own sandbox, bind paths to the OS spelling and complete isolated scratch cleanup before releasing the caller. Explain unsupported developer launchers.

## Capabilities

### Modified Capabilities

## Impact

macOS platform policy, private scratch lifecycle, ToolHost shell descriptions and retry diagnostics, contributor and user documentation. Keep unrestricted launches and normal checked store removal unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
