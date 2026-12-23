# Proposal

## Why

People can miss a finished turn or a review while working in another window.
The title should help them find Kuru without exposing conversation text or
replacing their old title after exit.

## What Changes

- Request a fixed desktop notification alongside the existing bell on recognized
  terminals when the window loses focus and work finishes or awaits a decision.
- Offer a bell-only preference and a silent setting. Keep missing focus reports,
  cancellation, failure, stored replay and headless use quiet.
- Extend title support where Kuru can restore the actual previous title,
  including native Windows consoles. Keep the current title wording.
- Document the terminal, multiplexer and focus requirements and publish the
  setting in the existing configuration schema.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-transcript-navigation` extends owned terminal signals and restoration.
- `configuration-schema` describes the notification preference.

## Impact

The TUI loop and terminal adapter, platform Windows console boundary, UI
configuration, published schema, user docs and native fixtures change. No
extra program, account, dependency, transport, migration or model behavior.

## Surfaces

- [x] interactive — title, audible signal and desktop request
- [ ] deploy — unchanged
- [x] integration — terminal capabilities, native console API and published schema
- [ ] agent-behavior — unchanged
