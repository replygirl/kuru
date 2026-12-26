# Proposal

## Why

Speaking a request should leave the user in control of the draft. Listening to a reply should convey the same public answer, even when several parts speak in turn.

## What Changes

- Add explicit terminal speech controls, an editable dictation result and interruptible playback in transcript order.
- Keep the selected source and activity visible in the terminal. Support a configurable push-to-talk toggle and the plain presentation.
- Bind optional remote recognition to the selected ChatGPT account. Playback stays local.
- Exercise the built terminal with isolated deterministic input and output. Publish operating instructions and the bundled device notices.

## Capabilities

### Modified Capabilities

- `local-speech` — connect the speech processors to the interactive composer and public replies.

## Impact

Terminal client, commands, key bindings, platform audio feature, device notices and user help. No runtime prompt, journal, permission, control protocol or channel extension.

## Surfaces

- [x] interactive — full-screen and plain terminal
- [ ] deploy
- [x] integration — installed speech processors, audio devices and existing subscription dictation
- [ ] agent-behavior
