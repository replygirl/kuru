# Proposal

## Why

Two edits far apart currently look like one replacement of everything between
them. A long removal can hide every addition, and large tool results are hard
to follow as a single JSON line. People need a way to inspect a settled call
while other work continues, without losing their draft.

## What Changes

- Compute contextual, independently labelled hunks and inline differences
  from already checked and redacted snapshots. Balance the first view across
  regions and sides, count omissions and page through longer changes.
- Reuse fenced-code classification for recognized file names and preserve
  the signs, change emphasis and indentation at every color depth.
- Summarize each card in one row. Move backward or forward into view,
  expand results according to their shape, and reveal more retained detail.
- Preserve existing private calls, model-facing output, authority, limits and
  temporary card lifetime.

## Capabilities

### New Capabilities

### Modified Capabilities

- `verified-file-edits` gains bounded contextual pages of the checked diff.
- `tool-cards` gains bidirectional navigation and readable structured detail.

## Impact

This changes the connector's receipt projection, transient runtime card
metadata, terminal rendering and navigation, fixture tests and published
tool and command guides. The connector gains a pinned Rust diff dependency.
No stored record or wire format changes.

## Surfaces

- [x] interactive — keyboard controls, scrolling and visual tool results
- [ ] deploy
- [x] integration — checked diff library and user-visible projection of existing external result shapes
- [ ] agent-behavior
