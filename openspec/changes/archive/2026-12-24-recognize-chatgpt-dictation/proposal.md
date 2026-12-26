# Proposal

## Why

A person choosing ChatGPT dictation needs a direct way to transcribe a clip under their approved sign-in. A changed account or failed request must never move a recording to a different destination.

## What Changes

- Give the active ChatGPT session a transcription operation returning editable text. Never dispatch a conversation turn.
- Bind each recording to the selected login and fixed transcription service. Reuse subscription retry and refresh rules.
- Encode bounded WAV data and test the wire with local synthetic clips.

## Capabilities

### Modified Capabilities

- `provider-tools` — explicit transcription through the active subscription.

## Impact

Connector, speech validation, protocol fixtures and developer notes. Device controls, chat submission, gateway integration and synthesis have separate owners.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — fixed ChatGPT service
- [ ] agent-behavior
