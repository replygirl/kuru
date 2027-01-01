# Proposal

## Why

The foreground review service has no controls in the terminal. People need to know who will see a proposal, what the service decided and how to return to ordinary prompts without restarting a conversation.

## What Changes

- Start ordinary interactive projects in Auto with an explicit mode switch on the existing permissions surface. Keep grant inspection and revocation.
- Offer the current provider and an explicit Jev choice. Support private guidance, a session-only host-shell decision and recent review details.
- Keep project preferences outside actor context. Preserve human prompts for missing reviewers, unavailable private state and ineligible calls.
- Cover the terminal, plain display, bounded history and private preference failures. Document default behavior and the evidence shared with each recipient.

## Capabilities

### New Capabilities

### Modified Capabilities
- `automatic-permission-review`: Interactive control and visibility of one-action reviews.

## Impact

Terminal controls and rendering, the command registry, private application data, user documentation and fixtures. No project-controlled permission mode, credential storage, release action or remote client authority. The optional model download is a separate integration.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
