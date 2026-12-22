# Proposal

## Why

Signing out currently clears the local ChatGPT session while the issuer may still accept the refresh token. A person should be able to end that grant and see what the issuer acknowledged even when the network fails.

## What Changes

- Attempt a single native revocation of the current refresh token under the same lease as rotation. Retain the local sign-out fence across remote failure and cancellation.
- Show the remote outcome separately from local sign-out in the CLI and describe its limits in the authentication guides.
- Verify request handling with isolated HTTP fixtures and supply a separate manual check using a fresh Kuru login.

## Capabilities

### New Capabilities

### Modified Capabilities

- `provider-tools` covers native ChatGPT sign-out and its interaction with credential rotation.

## Impact

The connector gains a typed logout report for command clients. The terminal app, authentication documentation and tests change with it. The stored record format, Responses API keys, MCP grants and inference paths stay unchanged.

## Surfaces

- [x] interactive — command output and cancellation
- [ ] deploy — no deployment change
- [x] integration — native ChatGPT OAuth
- [ ] agent-behavior — no actor behavior change
