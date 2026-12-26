# Proposal

## Why

Moving the mouse can discard a recording or draft in progress. The advertised playback stop key can also cancel a busy turn or answer a review. A reply that settles behind a panel or while another window has focus can disappear from the playback queue. An external editor can take over the terminal while audio keeps playing.

## What Changes

Preserve dictation across pointer activity while discarding it on actual edits or focus loss. Give active playback first use of the configured cancel key. Defer new replies while focus or a panel blocks playback, retaining the existing queue bound. Stop and await speech before yielding the terminal.

## Capabilities

### New Capabilities

### Modified Capabilities

- `local-speech` clarifies interruption, playback priority and delayed start.

## Impact

The changes affect terminal event dispatch, speech controller tests, terminal fixtures and voice guidance. They keep explicit opt-in, the current key map, existing user approval authority and fixed device-free test scenarios.

## Surfaces

- [x] interactive — input, audio indicators and editor handoff
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
