# Proposal

## Why

The transcript already preserves a fenced code block and its language label.
A single foreground color makes a string, a comment and executable text look
alike, especially when a long answer scrolls. Readers need consistent cues in
the draft, the settled answer and a page opened in the middle of a block.

## What Changes

- Classify borrowed source ranges for common programming, data, markup and
  build languages inside labelled fences.
- Reuse the active viewport's restart state for multiline constructs and
  keep counting, search and monochrome presentation independent of color.
- Add nine optional token colors to the validated palette with inherited
  defaults and update the published schema and documentation.
- Retain readable flat code for unsupported, oversized or incomplete blocks.

## Capabilities

### New Capabilities

### Modified Capabilities

- `terminal-themes` gains bounded language-aware code styling across supported terminal depths.
- `configuration-schema` gains optional syntax token colors in the existing palette.

## Impact

The TUI renderer, theme, tests, core palette validation, published JSON Schema
and terminal and configuration guides change together. No runtime files,
downloads, new dependencies, migrations or changes to message storage,
provider behavior, tool cards or serialized output are planned.

## Surfaces

- [x] interactive — conversation rendering
- [ ] deploy
- [x] integration — public configuration schema and native parser parity
- [ ] agent-behavior
