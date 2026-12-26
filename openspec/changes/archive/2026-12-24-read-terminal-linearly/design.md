# Design

## Context

The terminal drives a single session with a fair scheduler. Focus and notifications, projected tool cards, transcript items and visible-choice guards already live in its view. An active preview travels through a replaceable watch slot cleared at the end of a turn.

## Goals / Non-Goals

Keep the normal draw path intact. Share the session, projection and dispatch ownership with a text presenter. Preserve the separate headless contract and all private evidence boundaries.

## Decisions

1. Resolve the presentation from the first invocation snapshot. Reading the merged configuration at each refresh would give a checkout control over accessibility and could switch a live terminal under the person's hands.
2. Emit newly settled items from the existing view and handle terminal echo independently. Reading a buffer of flattened frames would repeat stable content, require a canvas and couple prompt editing to layout.
3. Carry the selected speaker's bounded visible summary in an optional nonblocking channel at the end of each successful outward request. Polling only the watch slot loses closely spaced summaries. Request-private records would expose a different source. Limit the channel to the configured speaking request budget and discard anything outside the active turn.
4. Translate numbered actions at the input boundary. Directly constructing command strings or touching approval senders would duplicate policy and lose prompt visibility checks.

## Operational surface

The installed interactive command still requires terminal input and output. The personal launch choice uses existing configuration capture and needs no extra package, service, secret or network permission. The terminal guard enables line editing, paste and focus reporting and restores them for editor handoff and all exits. The default full-screen renderer and the separate headless command remain available.

## Integration contract

The public schema describes the optional boolean at `ui.plain`. Only the personal source contributes this launch choice. The terminal uses the ordinary session driver, visible event projections, focused notification state and prompt-answer checks. Native PTY and Windows console fixtures exercise the same binary and independent control paths.

## Risks / Trade-offs

- [Old or pasted input might trigger a new decision] → keep separate number and text states, require a current visible target and preserve the existing explicit-action protections.
- [Terminal control sequences could be interpreted as output] → clip control bytes, use ordinary line breaks and reserve terminal commands for input modes, explicit copy and allowed focus signals.
- [Scrollback retains visible data] → explain this property, use only existing audience projections and verify redaction under scripted turns.
- [Independent session or editor transitions leave native input in the wrong state] → reuse the existing terminal guard on both paths and verify the real child after exit.
