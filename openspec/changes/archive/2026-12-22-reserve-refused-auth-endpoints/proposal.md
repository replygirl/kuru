# Proposal

## Why

The Linux pull request run 51251903864 stopped before the first refused refresh could reach its retry gate. The fixture drops its loopback listener before the request, so another parallel listener can take the port and receive a fake token request.

## What Changes

- Use loopback port zero for refusal-only requests in `packages/kuru-connectors/src/auth/tests.rs`. Keep a bound non-listening socket only for the explicit successful retry, then start listening on that same socket.
- Reproduce the competing bind at the original gap and verify ownership, real connection refusal, rollback and publication.

## Impact

Five connector fixtures can no longer target an unrelated listener. This changes no product authentication code, time limits, CI selection rules or required checks.
