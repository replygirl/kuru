# Proposal

## Why

A Windows restore cannot rename the validated stage when a progress observer still holds a handle to its data directory. Three real Windows restore cases failed at the final move with access denied after progress tracking started retaining that descendant.

## What Changes

- Transfer the fully settled restore stage to its publication step and release its last descendant handle before moving the parent.
- Keep the checked lifecycle lease and original maintenance authority through that single move. Refuse publication if a worker still owns the stage or its data handle.

## Capabilities

### Modified Capabilities

- `native-windows` makes progress handle lifetime explicit at restore publication.

## Impact

The native backup stage, its activation caller and regression fixtures. No new retry policy, persistence format or service.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
