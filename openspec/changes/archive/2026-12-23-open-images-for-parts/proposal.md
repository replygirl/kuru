# Proposal

## Why

A part can receive images attached by a person. It also needs to inspect an image it finds in a project without reading the bytes as text or exposing a second part's history.

## What Changes

- Add a path-based `image_read` tool with the same checked file target, nested instruction review, media limits and preparation used by native reads and explicit attachments.
- Offer it for compatible ChatGPT subscription requests. Carry a successful image alongside its matching tool result on the caller's continuation and in its private history.
- Show bounded, redacted dimensions and scaling to the terminal, direct CLI, hooks and public observations. Keep all pixels out of those surfaces.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `configuration-schema` recognizes the native file selector and path rules.
- `provider-tools` checks combined authority, actual model and call identity for image reads.
- `content-block-messages` keeps the result and image together across continuation and private history.

## Impact

Core permissions, schema, connector tool projection, actor dispatch and receipts, native terminal and CLI evidence and docs. No new provider, attachment table, service operation or dependency. Clipboard capture remains separate.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
