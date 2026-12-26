# Proposal

## Why

A recording delivered by a messaging service often uses compressed audio. Local recognition and signed-in dictation should receive the same bounded mono signal without trusting the file name or installing a separate decoder.

## What Changes

- Admit an explicitly supplied voice attachment with a supported container, codec, rate and channel count.
- Convert a short mono or stereo message to the existing speech format. Refuse ambiguous, unsupported, excessive or invalid content.
- Record exact Rust dependencies, licenses and deterministic codec fixtures.

## Capabilities

### Modified Capabilities

- `local-speech` — local conversion of inbound voice messages.

## Impact

Speech connector, workspace dependency pins and notices. No transport, microphone use, account activation, persistence or chat command.

## Surfaces

- [ ] interactive
- [x] deploy — built-in codecs and license notices
- [x] integration — channel media bytes
- [ ] agent-behavior
