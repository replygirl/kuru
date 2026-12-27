# Proposal

## Why

Kuru can now retain typed images and send them in subscription requests. A person still needs an explicit way to select local files, see what will be shared and correct a bad selection without losing their draft.

## What Changes

- Add a keyboard panel to inspect, attach or remove project images on a local draft. Show dimensions, reductions and a transcript placeholder.
- Accept repeatable `--image PATH` arguments on `kuru run` with the existing text or pipe input. Preserve exact retry, structured refusals and stdout framing.
- Use one checked file-read and image preparation path. Keep path names, pixels and attachment authority out of queue events, command expansion and relay requests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `content-block-messages` prepares local image files within existing authority and media limits.
- `interactive-composer` selects and submits attachments with a specific local draft.
- `headless-run-stream` binds repeated image arguments to one-shot input and explicit retries.

## Impact

Connector file access and preparation, runtime local access, the terminal composer and one-shot CLI, docs, local HTTP, native terminal and managed-memory fixtures. No new dependency, stored format, model tool, account authority or public control operation. Clipboard capture and model-initiated image reads follow separately.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
