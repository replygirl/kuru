# Proposal

## Why

Voice input needs a local path on an offline machine. A user must be able to dictate without authorizing a new service, and playback must say only the words supplied by the public interface. Test the engines and their real model before coupling this to devices, packaging or terminal state.

## What Changes

- Add bounded English transcription and two embedded English synthesis voices behind the connector boundary.
- Verify the exact recognition model in memory before decoding. Keep recordings and synthesized audio in memory, support cancellation and cap the worker count.
- Record exact dependency pins, notices and a deterministic offline proof with an explicitly selected build input.

## Capabilities

### New Capabilities

- `local-speech` — process bounded speech and text locally without tool, provider or prompt authority.

## Impact

Changes affect the workspace dependency pins and lockfile, connector crate, its native tests and its third-party notices. A subsequent change supplies the verified model to ordinary builds. This stage has no user command, device access or effect on an ordinary turn.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — checked model and offline engine behavior
- [ ] agent-behavior
