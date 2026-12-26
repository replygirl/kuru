# Proposal

## Why

A copied Kuru data directory can currently include the user's ChatGPT access, refresh and identity tokens. A host with a credential store can keep the tokens in that store while preserving login, refresh and logout semantics.

## What Changes

- Under the existing authentication lease, select native storage for a new sign-in when the OS provides it. Keep the private file only on a host without that facility. Never fall back after a previously selected native store becomes unavailable, locked or denied.
- Verify an existing file sign-in in the native service before publishing a bound nonsecret marker. Recover at any interruption without prompting for another login or mixing token generations.
- Report the location and precise refusal on the CLI, interactive status and doctor. Preserve pure status reads, account and revision checks, late-refresh fences, and explicit API-key routing.
- Prove migration, competing clients and native activation using only an isolated test service, generated fake credentials and a local loopback issuer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `native-secret-storage` — bind this provider's sign-in to its checked operating system service, preserve the private file only where there is no credential store, and make the location visible.

## Impact

The change touches authentication in `kuru-connectors`, account controls, doctor and terminal tests in `apps/kuru-tui`, user guidance and managed specifications. There is no new configuration setting. MCP credentials, memory keys, API-key lookup and inference transport are independent.

## Surfaces

- [x] interactive — sign-in, sign-out and account status
- [ ] deploy
- [x] integration — native storage and loopback authentication
- [ ] agent-behavior
