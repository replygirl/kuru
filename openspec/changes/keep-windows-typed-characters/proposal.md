# Proposal

## Why

On Windows, Kuru can lose characters that are not on the keyboard layout. Typing or pasting `we’d` into the classic console sends `wed` to the model, and curly quotes, dashes, ellipses and combining accents disappear the same way. Nothing tells the user that the prompt changed.

The console sends such a character as an Alt code, which carries it only on the release of the Alt key. crossterm 0.29.0 reports that as a key release, and Kuru ignores releases. Two open pull requests fail their Windows tests on this (jobs 160200428663 and 160200506415).

## What Changes

- A character entered as an Alt code is inserted once, wherever Kuru accepts text on Windows.
- Ordinary key releases still do nothing, including those that carry a character with no matching press. Windows Terminal sends dead keys that way.

## Capabilities

### New Capabilities

### Modified Capabilities

- `native-windows`: typed characters must reach the draft exactly.

## Impact

`packages/kuru-platform` (console input) and `apps/kuru-tui` (the Windows event stream). crossterm still reads and decodes every event. Other platforms do not change.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
