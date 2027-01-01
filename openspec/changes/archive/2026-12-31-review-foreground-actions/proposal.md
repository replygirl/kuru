# Proposal

## Why

The permission engine currently treats a user's explicit request to ask and
an unresolved fallback as the same decision. A foreground application needs
to preserve that distinction when offering automatic review. The caller
also needs a way to change modes during a slow decision without accidentally
authorizing stale work.

## What Changes

- Let a local foreground caller supply a turn-bound reviewer with a trusted
  request and user guidance. Preserve current approval behavior for all
  callers that do not attach one.
- Check policy before inference. Only review complete, eligible invocations
  and retain human control over lifting confinement, durable grants and
  unresolved risks.
- Add a bounded, cancellable decision procedure with a fast first pass, a
  selective second pass and content-free observations. Exercise effects
  and privacy with controlled reviewers.

## Capabilities

### New Capabilities
- `automatic-permission-review`: Foreground one-call review, switching, evidence boundaries and fallback to human approval.

### Modified Capabilities

## Impact

Core rule matching and connector permission dispatch, their tests and the
architecture guide. This is the review mechanism. Separate changes will
attach the real reviewer transports and expose the terminal controls.
No new dependencies, secrets, active network path or release behavior.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
