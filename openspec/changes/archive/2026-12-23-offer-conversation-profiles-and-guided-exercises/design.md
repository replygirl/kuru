# Design

## Context

One instruction builder supplies peers with a stable common prefix followed by
their private identity and phase. The checked prompt catalog already retains
the source bytes the person reviewed. Mode statements and session checkpoints
already have validation and publication boundaries.

## Goals / Non-Goals

Keep the former register byte exact. Reuse one instruction path, the terminal's
existing command catalog and the same checked storage used by mode selection.
Leave content for future authored modes, developmental procedures and live
model judgments outside this change.

## Decisions

- Keep a parallel collection in the existing Markdown discovery pass. Bind
  project entries to their own authority category appended after existing
  category tags. Independent directory scanning would duplicate private-root,
  path and identity checks. Prefer the checked project name over a personal
  name and reserve `default`.
- Persist a small reference to the selected name and content. Copying bodies
  into preferences could silently resurrect changed or removed instructions.
  An unavailable selection keeps the session inspectable with a reset path.
  Emit metadata after checked writes. Keep step text after the common prefix
  so changing the step does not invalidate the register shared by peers.
- Resolve the optional exercise list through ordinary mode declarations.
  A step can repeat, skip or return to an earlier unconditional step based
  on the number of completed turns since opt-in. Checked numeric limits
  and one active step keep the cursor bounded. Model output, wall time and
  extra classification calls cannot reliably establish human consent.
- Store exercise progress in the same checkpoint as the completed answer.
  Separate background writes risk advancing twice across a lost receipt.
  A fork does not convey opt-in. A different mode ends the existing run.
  Use the settled UI cancellation path for mid-turn exit. Keep its key
  ahead of overlay handling, with a slash command for terminals that consume
  flow-control keys.

## Risks / Trade-offs

- [Untrusted wording] → Validate and review bytes, keep existing grants and
  isolate user-facing labels from instructions and private memory.
- [Resuming a changed mode] → Check the stored declaration identity and
  cursor before further dispatch, while keeping voluntary exit available.
- [A successful answer races cancellation] → Preserve the accepted journal
  result and stop remaining exercise work on the settled session.
- [Narrow screens] → Prioritize the exit hint, and exercise real completed
  terminal frames at 80 and 120 columns on native runners.

## Operational surface

Use the existing native terminal, peer runtime and private store on macOS,
Linux and Windows. No new listener, network route, secret, service process,
architecture, connection or binary is required. The tests run on local
terminals with isolated stores and fake providers. The exercise declaration
used by the fixture exists only in the test target.
