# Proposal

## Why

Some legal configuration selections fail before a command can use them. The parser rejects escaped templates in repository commands, unrelated locked sections can veto a local edit, and an automatic catalog choice can override the required provider default. Optional guidance roots and status messages also conflate missing, unrelated and disabled inputs.

## What Changes

Handle literal escape sequences without permitting substitution outside reviewed fields. Retain command scope for edit previews and status. Honor locked defaults through catalog and live model changes. Resolve optional user directories conservatively and explain unavailable agents and engine inspection errors without exposing values.

## Capabilities

### Modified Capabilities

## Impact

The core configuration loader, prompt roots, edit planning and model selection, terminal settings, tool host root exclusions, external agent diagnostics, managed engine inspection and reference docs.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
