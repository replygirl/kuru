# Design

## Context

The credential lease serializes publication and rotation. A revision without a session prevents a previously started login from reviving the grant.

## Goals / Non-Goals

Keep that fence and the existing route separation. This changes sign-out only. There is no token export, automatic route discovery or cross-application account management.

## Decisions

- Hold the lease through revocation and revision publication. Reading before acquisition could select a stale token while another process rotates it.
- Treat an incomplete reply or interrupted rotation as unknown. An HTTP acknowledgement alone cannot establish that the issuer recognized the token.
- Await local settlement even after an interrupt. Dropping both operations on Ctrl-C would leave a local session behind.

## Operational surface

The installed CLI uses the same private store on each supported architecture. Logout opens no listener and needs no API key, project configuration, memory service or new secret. The single outbound operation uses the existing auth transport bounds. Failure to publish local sign-out must be visible and fail the command.

## Integration contract

Send one JSON POST to `https://auth.openai.com/oauth/revoke` with `token`, `token_type_hint=refresh_token` and the native `client_id`. This follows the issuer-specific [public client transport](https://github.com/openai/codex/blob/main/codex-rs/login/src/auth/revoke.rs). The token endpoint and client stay fixed. Loopback fixtures substitute only the test issuer. No response text or credential reaches the presentation layer.

## Risks / Trade-offs

- [Issuer drift] → Keep the wire assertion independent of implementation constants and test a disposable session separately.
- [Remote delay during sign-out] → Cancel the network wait on interrupt and retain local cleanup. Do not retry a revocation with an ambiguous result.
