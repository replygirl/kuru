# Proposal

## Why

An approved outbound agent cannot currently call another Kuru installation, because local ingress requires a bearer token. Blindly attaching credentials to an unverified interface or forwarding peer diagnostics could expose private data.

## What Changes

- Keep the existing alias-to-URL map and add optional per-alias HTTP header references to environment variables. Include references in workspace trust, permission context and the published schema.
- Fetch the configured agent's public card without credentials after authorization. Check the exact endpoint, JSON-RPC 1.0 binding, text modes, capabilities and supported security requirements before an authenticated message.
- Use fixed diagnostics, refuse redirects and omitted or malformed authentication, and prevent reflected secrets or private server errors from reaching tool or protocol output.
- Cover the documented path against a real isolated Kuru listener and local HTTP fixtures. Publish the supported contract and bounds.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `workspace-trust` covers complete route approval when references and endpoint come from different layers.
- `configuration-schema` covers bounded per-agent header references.
- `provider-tools` covers authorized card negotiation, credential use and safe public errors.

## Impact

Updates core configuration, connectors, runtime, detached dream configuration reduction and the matching docs, schema and fixtures. The message and task lifetime, ingress session mapping, part grants and streaming are separate changes. No new provider, credential store, public control surface or memory schema.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
