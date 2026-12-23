# Proposal

## Why

Users reading a technical answer lose the relationships between its columns
and list items when the terminal treats markup as punctuation. The streaming
draft and settled transcript also use different formatting rules. A reader
scrolling or searching through a long reply needs the same layout that the
terminal drew during the turn.

## What Changes

- Format user and assistant messages with nested ordered, bulleted and task
  lists, headings, quotes, code blocks, rules, tables, links and inline emphasis.
- Preserve source line boundaries, literal command and tool output, safe terminal
  text, navigation anchors and the bounded streaming tail.
- Show link destinations on terminals without known direct hyperlink support.
- Document supported syntax and fallback behavior.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-transcript-navigation` gains source-aware Markdown presentation for messages and the draft.

## Impact

The TUI renderer, terminal capability detection, native terminal and layout
tests, interface documentation and existing workspace dependency pins are in
scope. Session storage, export, headless output, providers and tool data stay
unchanged. No migration or new configuration is needed.

## Surfaces

- [x] interactive — console presentation and navigation
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
