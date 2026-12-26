# Require contact consent for a public exchange

## Why

A mode can require the recipient's consent before one peer reaches another. A public exchange presently checks visibility and reach but still sends the first speaker's answer to the second speaker without that consent. The unapproved request also consumes a model call.

## What Changes

Keep the existing checks on both speakers. When the mode requires contact consent, tell the first speaker how to ask before finishing. Check the exact current grant before handing the answer to the second speaker. Without it, retain the first reply and the existing no-reply label. Keep the explicit invitation free of proposed wording. Account for real consultations and completed work only.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The runtime expression path, the shared prompt fingerprint, focused tests and reply guidance. No new permissions, storage or external interface. Modes without contact consent keep their existing requests.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
