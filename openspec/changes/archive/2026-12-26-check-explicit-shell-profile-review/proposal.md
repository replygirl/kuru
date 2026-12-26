# Proposal

## Why

The once-only permission fixture still looks for fixed numbered choices after terminal keys became configurable. The trust matrix also serializes a shell profile into the same case that is supposed to exercise a single shell flag override.

## What Changes

Inspect the visible once-only, deny and unavailable options and exercise the keys. Check the flag-only and explicit project profile cases separately, retaining the existing checks against command effects.

## Impact

Only terminal and workspace-trust acceptance fixtures. Review scope, runtime authority and command behavior are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
