# Proposal

## Why

A reasoning-only completion could create an empty assistant record. Notices also reported unrelated history or lost earlier omissions on later provider requests. A blank summary could fail an otherwise valid draft.

## What Changes

Admit native groups only alongside a usable assistant reply. Keep ordinary draft and tool behavior available when summaries cannot be stored. Count omitted eligible groups through fallback and tool continuations.

## Capabilities

### Modified Capabilities

## Impact

Responses replay and runtime history persistence, context counts and local regression tests.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
