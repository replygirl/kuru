# Proposal

## Why

Kuru has a typed image block, but the native provider currently rejects it. Path attachments, clipboard images, headless files and an image tool need one checked representation before they can share ordinary conversation delivery.

## What Changes

- Recognize bounded PNG, JPEG, WebP and static GIF input from bytes, apply orientation, resize proportionally when needed and present the reduction to callers.
- Send image blocks in subscription user messages and checked function outputs as native visual content. Preserve the existing API-key, demo, unsupported-content and text paths.
- Honor known model incompatibility, count and payload limits, and measure visual input separately from text and native continuation data.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `content-block-messages` permits checked image input while keeping existing answer and inspection projections.
- `provider-tools` defines isolated subscription input, image validation and provider refusals.
- `context-usage-accounting` measures image tokens without labeling encoded pixels as text.

## Impact

Core context reporting, provider model discovery and encoding, connector-owned image codec, focused HTTP fixtures, workspace dependency pins and lock, review of any added compression dependent, and protocol documentation. No user input gesture, new permission, durable format, memory schema or live authentication change. Terminal, CLI, tool and clipboard entry points follow independently.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
