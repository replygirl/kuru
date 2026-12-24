# Proposal

## Why

An attached session driver can accept input but it cannot yet ask a person about a tool call or new project instructions. An editor needs a way to present the exact request without gaining authority through its own declaration of human presence.

## What Changes

- Allow the person starting a host to opt its original connection into tool answers, remembered tool grants and instruction reviews separately.
- Give the original tool reviewer the option to offer one identified question to a specific attached client for a single allow or deny decision.
- Route the first valid answer to the existing evaluator. Keep prompts private, require capacity for the full review, notify all offered clients of settlement and withdraw review access on disconnect.
- Document the methods and test actual tool effects, refusals and competing surfaces.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `session-control` gains private, scoped review requests and answers.

## Impact

Runtime session coordination and the CLI host gain a private question channel. Existing permission and workspace review rules keep authority over the decision and its scope. No changes to storage, inference, sharing defaults or endpoint access.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
