# Design

## Context

The immutable permission service already knows every configured endpoint. The public agent card advertises A2A 1.0 JSON-RPC and HTTP Bearer. Credentials must stay outside tool arguments, peer-controlled URLs and diagnostic messages.

## Goals / Non-Goals

Give approved actors the configured authentication transport and refuse unsupported peers before sharing text. Preserve old alias syntax and the current direct-message contract. Streaming, durable task management, remote search, per-user logins and new sharing policy are separate work.

## Decisions

- Keep `external_agents` as URL strings. `external_agent_headers` maps alias and HTTP field name to an environment reference. Validate both together. Keep old permission and trust digests for routes without header references.
- Evaluate the real alias and final arguments using the retained route before any network access. Bind authentication to that immutable route. A public well-known card can describe available bindings but cannot choose another destination.
- Parse the A2A 1.0 interface and security declaration, choose only a compatible text JSON-RPC route, then resolve static header values. Do not follow redirects. Validate the root and cancellation again before dispatch. Keep the serial effect indicator clear for local refusal or a failed card.
- Keep wire errors and response parsing behind connectors. Use typed turn errors to project fixed categories on ingress and refuse reflected credentials before returning a tool result.

## Risks / Trade-offs

An agent without a compatible public card cannot accept a message. A new fetch on each authorized invocation avoids caching a stale identity or credential. Conservative rejection of reflected values can omit otherwise useful peer output. A static credential authorizes the configured destination only and cannot make a peer's response trusted.

## Integration contract

Follow the [A2A 1.0 specification](https://a2a-protocol.org/v1.0.0/specification/) for `AgentCard`, `SecurityRequirement`, `SendMessage` and the JSON-RPC version header. The configured interface and the card must agree. The local Kuru part path has its own card. Use full static HTTP field values including the Bearer prefix. Require HTTPS or literal loopback for credentialed routes. OAuth, OIDC, mTLS and redirected endpoints are unsupported.

## Operational surface

No remote discovery, credential acquisition or storage is introduced. Operators rotate values in their process environment. Configured value references are reviewed as authority. The existing `serve` command still requires its own bearer. Diagnostics, event traces, local receipts and exports must not contain resolved header values.
