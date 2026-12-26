# Proposal

## Why

On Windows, Kuru still loses two kinds of typed input. An emoji typed or pasted in Windows Terminal never reaches the draft. Holding a key down can type fewer characters, or delete fewer, than the keyboard reported.

Both come from how crossterm 0.29.0 reads console records. Windows Terminal sends each half of an emoji as a press and a release, and the releases break the pairing. The console reports a held key as one record with a repeat count, and crossterm ignores the count.

## What Changes

- An emoji from Windows Terminal is typed once.
- A held key acts exactly as many times as the console reports, even when another repeat arrives while Kuru is reading.
- In a console that refuses Kuru's input writes, such as an elevated one, every key still works. Only a repeat that arrives during a read can be lost there.

## Capabilities

### New Capabilities

### Modified Capabilities

- `native-windows`: every typed character is inserted exactly once, and a held key acts as often as Windows reports.

## Impact

The console input reader in `packages/kuru-platform` and the Windows event stream in `apps/kuru-tui`. crossterm still decodes every event. Other platforms do not change.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
