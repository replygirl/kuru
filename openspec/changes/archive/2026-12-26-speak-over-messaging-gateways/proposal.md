# Proposal

## Why

A paired person may prefer to send a voice message or hear the response when typing is inconvenient. The receiver already controls admission and delivery, so recordings can use the installed speech engine without introducing another way to submit a turn or approve a tool.

## What Changes

- Keep gateway voice disabled by default. Let the local operator choose `--voice input` or `--voice both` for one foreground run and disclose the processing source.
- Download and transcribe a bounded recording only after the existing address and destination checks. Submit its text as ordinary conversation. Only typed, addressed control messages can still grant or deny an operation.
- When requested, send a complete local reading of the settled public answer after the readable reply succeeds. Identify the speaker without disclosing private actor data.
- Exercise the gateway with a local messaging fixture, synthetic audio, real session storage and the normal reviewer.

## Capabilities

### New Capabilities

### Modified Capabilities

- `messaging-service` — opt-in voice input and public reply audio on the existing foreground receiver.

## Impact

The gateway command, channel public reply projection, delivery tests and channel documentation. No change to stored audio, credentials, workspace authority or tool policy.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
