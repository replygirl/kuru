# Proposal

## Why

Terminal mouse capture makes copying a reply difficult, especially when a
remote shell separates the terminal from the application. Native screen
selection can also include gutters, hidden Markdown syntax and line wraps.
People need a way to choose the source message without disturbing their draft.

## What Changes

- Use the drawn layout to select public text messages, toggle card headers and
  place the composer caret. Keep modal choices under keyboard control.
- Let the keyboard select messages across saved pages and release or retake
  mouse capture for native terminal selection.
- Send the selected public text or latest settled reply on an explicit
  keyboard or `/copy` request. Refuse over-limit, stale and private data.
  Report delivery to the terminal without guessing clipboard state.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-transcript-navigation` gains pointer targets, keyboard selection,
  controlled mouse release and bounded source-text clipboard writes.
- `command-registry` gains the interactive `/copy` entry.

## Impact

Changes the terminal UI, existing crossterm features, interactive command
registry, native terminal tests and published commands and tools references.
No public record, provider, runtime or file export formats change. The
application gains no external executable, clipboard read or network access.

## Surfaces

- [x] interactive — mouse handling, keyboard controls and visible feedback
- [ ] deploy
- [x] integration — terminal mouse modes and OSC 52 clipboard writes
- [ ] agent-behavior
