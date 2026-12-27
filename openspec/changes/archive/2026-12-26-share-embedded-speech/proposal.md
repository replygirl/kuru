# Share the verified speech model

## Why

The local macOS application includes three copies of the pinned speech model when command, microphone and gateway recognition are linked. The 289,131,184-byte compiler artifact exceeds the existing 268,435,456-byte private packaging input ceiling before installation or update can be tested.

## What Changes

Provide a single static model to every caller. Keep all release, compiler input and speech model checks intact.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the storage of `SPEECH_MODEL` in `apps/kuru-tui/src/cli.rs` changes. The build verifier, embedded-runtime requirement, callers, notices and model pin are unchanged.

## Surfaces

- [ ] interactive
- [x] deploy — installed binary layout
- [ ] integration
- [ ] agent-behavior
