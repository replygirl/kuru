# Design

## Context

The terminal receives motion events even with no mouse button pressed. The controller treats all mouse events as draft edits. When playing, it may stop the job and still send the same key to a second handler. Pending audio is also cleared when a modal or focus change delays its first frame. The bindings editor has a separate entry from the draft editor.

## Decisions

Let the controller process speech controls before question handling. An open modal already makes the composer ineligible for capture. Consume the configured cancel key on active playback. Leave the interrupt action and inactive dispatch unchanged. Keep the existing checks for editing, loss of focus and newly unavailable composer state.

Use the existing bounded queue while waiting to start and the existing cancellation and join path before terminal handoff. No new worker, polling or state file is needed.

## Operational surface

The native interactive application uses the existing audio backend. The test binary selects only the fixed device-free fixture and an isolated editor. Terminal tests run on a local PTY or Windows ConPTY with an ephemeral loopback provider and private temporary data. They require no microphone, speaker, live service or credentials.

## Risks / Trade-offs

Delayed replies might no longer be wanted. The existing stop and disable commands still clear the pending queue. Playback already in progress is stopped on focus loss. Users can press cancel again to direct it at the remaining operation.
