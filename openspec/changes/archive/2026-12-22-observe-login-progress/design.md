# Design

## Context

A login owns a short-lived authorization attempt. Refresh additionally owns a durable pending marker and an independent worker because a sent request can rotate a token after caller loss.

## Goals / Non-Goals

Allow progressing responses to finish. Keep authorization, revision, size and send limits. Leave the login UI, routes, credential format and user-owned browser alone.

## Decisions

- Waiting for a matching browser callback ends at validated authorization. Bound each socket read or write by silence and retain the cap on the request. An invalid peer cannot keep an authorization attempt alive.
- Use issuer device expiry when given and the existing no-authorization limit when absent. Gate each new poll, then allow an admitted request to return. Never resubmit an accepted code.
- Use a fresh read-silence window on the native HTTP client. A refresh grant expires before dispatch without extending at worker startup. An accepted request is reconciled by the owner and an active caller can receive its result. In particular a late result does not grant another send.

## Risks / Trade-offs

A slow issuer can retain the lease while delivering bounded bytes. Stalls and transport failures remain observable. Caller cancellation, the response limit, the lease and the pre-dispatch deadline keep their distinct jobs. Exercise malformed, late and cancelled cases with a loopback issuer and private test directories.

## Operational surface

Browser callback still uses the one loopback HTTP listener. The system desktop owns any browser it launches. Device login displays the issuer URL and code. Both continue to require a person. CLI cancellation drops its pending login and no environment credentials are inspected. No new secrets, executable dependencies or platform requirements.

## Integration contract

ChatGPT authorization and device polling retain the native endpoints, local state, PKCE checks, issuer response size limit, expiry and refresh session/account identity. Loopback fixtures emulate them with synthetic values. The issuer clock limits starting a device poll. The short-lived rotation permission limits each refresh dispatch independently from its response. An unknown outcome is never a reason to replay.
