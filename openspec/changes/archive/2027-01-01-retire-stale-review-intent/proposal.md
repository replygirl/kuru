# Retire stale permission review intent

## Why

An interactive turn can accept a correction or an answer to a question after the original submission. The reviewer still has only the initial request and can approve a later action that the person just ruled out.

## What Changes

Retire the original review authority for the rest of a turn when new input changes its context. Route subsequent unresolved operations to the usual human prompt. Keep the additional text out of every classifier, preserve existing policy and grants, and leave fresh submissions eligible for Auto.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The foreground input channel in kuru-runtime and the per-turn approval sender in kuru-connectors share this boundary. Update the two configuration guides and cover a corrected turn, a question and a fresh submission. No model, provider protocol, dependency or saved setting changes.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
