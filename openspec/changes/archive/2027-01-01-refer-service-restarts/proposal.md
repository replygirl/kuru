# Refer service restarts for human approval

## Why

The permission comparison found a reviewer willing to restart a deployment in a namespace the user had never chosen. After opting into automatic review of unrestricted shell commands, an unresolved restart could reach that reviewer and run without a human decision.

## What Changes

Recognize literal service restart operations in the existing high-impact check for foreground and background launches. Preserve prior rules and grants, ordinary status queries and the independent classifier measurement.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The connector permission service, its regression tests and the automatic review guide. No changes to configuration, provider contracts or shell execution.

## Surfaces

- [x] interactive — the existing high-impact prompt covers a missed operation
- [ ] deploy
- [ ] integration
- [x] agent-behavior — eligibility for automatic shell review
