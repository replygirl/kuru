# Design

## Context

The terminal already submits editable text and presents explicit foreground decisions. Native devices, the local embedded model, local synthesis and subscription transcription have separate checked interfaces.

## Goals / Non-Goals

**Goals:** Visible, interruptible, opt-in dictation and read-aloud with no new runtime authority. Keep ordinary typing responsive and independent of engines or devices.

**Non-Goals:** No background listening, audio archive, permission recognition, transport for audio on the control API or messaging delivery. No automatic fallback, provider inference from voice or general speech service settings.

## Decisions

- Maintain per-terminal settings. Explicitly select local or ChatGPT recognition and local playback. Do not let a project open the microphone or send audio through configuration. Capture only after rendering its state.
- Run bounded device and processing work off the event loop. Stop and discard on interruption or exit. Recheck eligibility before inserting the result. Only the person submits a draft.
- Take text and speaker identity at public turn presentation. Keep the visible order and identify each speaker by name. Do not read storage, history, private events or streaming fragments for playback.
- Use the existing configurable composer key and slash command surfaces. Use isolated deterministic devices in tests so native runs need no real conversation or hardware.

## Integration contract

The terminal supplies bounded mono samples to local recognition or the exact signed-in session chosen before capture. No other provider, API key or channel participates. Local synthesis receives bounded text passages with speaker identity. The application owns the terminal lifecycle and never forwards audio to a runtime client.

## Operational surface

The interactive process uses one native input or output stream at a time and the installed model on its host architecture. Only explicit ChatGPT dictation uses the existing outbound authenticated connection. No listener, new secret, runtime download or service container is required. Fixtures run on a native terminal with fake devices.

## Risks / Trade-offs

A cancelled task could outlive its visible indicator. Retain ownership through stop, make blocking workers observe cancellation and suppress late results. Separate the composer from prompts and prevent runtime execution of recognized command syntax without an explicit user action. Pay engine startup costs only for selected speech work.
