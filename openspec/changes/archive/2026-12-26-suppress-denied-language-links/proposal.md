# Proposal

## Why

Language server free text can wrap a local file URI in a Markdown autolink. The URI then bypasses the absolute-path filter, so an actor can see a name denied by file permissions.

## What Changes

Recognize local file URIs at punctuation boundaries and handle angle-bracketed paths in existing bounded text projection. Keep ordinary prose, relative imports and web links useful.

## Capabilities

### Modified Capabilities

## Impact

The connector language-result formatter and isolated language-server fixtures. No protocol, tool permissions or source reads change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
