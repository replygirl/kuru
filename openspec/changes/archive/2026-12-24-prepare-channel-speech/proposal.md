# Proposal

## Why

The terminal reads long replies in short passages. A messaging service needs one complete upload that fits its byte limit. Repeating the terminal's splitter in each adapter could cut words or clip the end of an answer.

## What Changes

- Share the Unicode-safe passage iterator between playback and attachment rendering.
- Let a caller convert a complete bounded public reply into one in-memory WAV, including its header in the same limit used to accept a recording.
- Keep delivery, permissions, speaker attribution and opt-in with the gateway caller.

## Capabilities

### New Capabilities

### Modified Capabilities

- `local-speech` — return a bounded complete recording or an error without partial data.

## Impact

The speech connector and the terminal playback worker. No new model, device, dependency, network endpoint or stored format.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
