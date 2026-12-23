# Design

## Context

The transcript keeps two adjacent public pages plus bounded local items.
The renderer already counts each item and card and paints a viewport. Speaker
labels can be arbitrary and projected paste chips can be shorter than their
underlying source text.

## Goals / Non-Goals

Reuse those boundaries. Span selection in the editor, drag selection inside
the application, global key remapping and native clipboard readers are outside
this change.

## Decisions

- Keep hit targets for the most recent completed frame. Use its item and card
  rows, composer viewport and grapheme layout. Estimating from raw line
  numbers would misplace clicks on wrapped Markdown, code and collapsed chips.
- Keep the selected identity separate from the scroll anchor. Use the public
  reader's existing source, epoch and bounded continuation handling to cross
  pages and find a latest reply outside this window. Caching a second history
  would duplicate large bodies and risk returning stale text.
- Require public text provenance. Check a bound temporary projection against
  its public source before copying when its body could have changed. Reading
  display rows would include decorations and expand wrapped lines.
- Use crossterm's OSC 52 command on explicit requests. Limit raw text to
  64 KiB before encoding for a single write. The terminal may ignore the
  request. A desktop helper would add an installation requirement and target
  the wrong machine on a remote connection.

## Risks / Trade-offs

- The user switches sessions before a read returns → reject stale results and
  never substitute a different message for a missing selection.
- Mouse handling interferes with a prompt → keep input priority and ignore
  background clicks while overlays own interaction.
- The terminal blocks clipboard writes → report the handoff, explain native
  selection and export and avoid any clipboard query.

## Operational surface

Use the existing terminal session guard, cleanup paths and console mode
abstraction. No new process, credentials, network connection or disk store.
On Windows the initially captured input mode can itself enable mouse events
while disabling selection. Use the retained console input handle to apply
[Quick Edit with extended flags](https://learn.microsoft.com/en-us/windows/console/setconsolemode)
while clearing mouse input. Preserve other active bits. The fixture injects
[native mouse records](https://learn.microsoft.com/en-us/windows/console/mouse-event-record-str)
beside its existing focus records and checks the native modes with an
independent console observer.

## Integration contract

Mouse capture starts enabled. F12 releases and retakes it. F11 enters message
selection, arrows navigate and Enter sends. Alt+Y and `/copy` share a single
bounded writer for the terminal clipboard. No protocol or model receives
these actions.
