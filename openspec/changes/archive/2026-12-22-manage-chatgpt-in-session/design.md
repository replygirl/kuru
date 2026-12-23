# Design

## Context

The CLI currently constructs a credential-pinned provider before the harness. It has separate authority for model discovery and a checked fast path for completed retries. The terminal already serializes commands and retains waiting drafts. The existing browser and device handlers publish under the credential lease.

## Goals / Non-Goals

Keep one running harness, the existing store and the existing billing route. Leave MCP commands, external browser lifetime, issuer protocols, tool review and the Dolt schema alone. Require no live account or external service for the fixtures.

## Decisions

1. Put an idle-only login replacement behind the connector's provider interface. Keep requests pinned to one immutable provider for their entire duration. Reconstructing the harness would disturb the current driver, conversation and pending work. Blindly reading the latest login on each send could expose earlier context.
2. Bind private destination evidence to canonical project scope and the checked physical store instance, using a project-specific digest of the account. Retain a distinct initial destination only for a reserved, verified empty new store. A restored history scope or an existing login cannot establish that a prior project used that destination. Use checked, bounded publication separate from exported history and revocable credential material.
3. Keep status and authorization guidance in transient presentation state. Existing terminal cancellation joins the owned operation before returning to the draft. Transcript messages would make copy, search and export accidental disclosure paths.
4. Allow native catalog discovery after sign-in while content remains blocked. Keep API-key and demo inference unchanged. Send queued messages through ordinary dispatch only on same-destination success. Explicitly withdraw input on an account change to avoid silently retargeting it.
5. Use narrow, test-support-only numeric loopback endpoints for a real binary, with no production overrides. The real browser handoff stays independent of the test issuer.

## Operational surface

The existing terminal binary on each supported architecture uses the same native login, browser callback on IPv4 loopback port 1455, private data directory and optional Responses environment variable. There are no new production listeners, containers, external secrets or concurrent logins within one terminal. Browser launch stays a desktop handoff.

## Integration contract

The connector owns the existing fixed issuer, code exchange, catalog, revocation and Responses requests. A test-support fixture serves those paths on numeric loopback in isolated child processes and issues synthetic token and account strings. The app uses opaque local approval evidence, a checked physical instance string and the connector's exact login pin. All database and issuer payloads keep their existing wire formats.

## Risks / Trade-offs

- [Concurrent launch or replacement] → Serialize initial evidence, fail closed on ambiguity and verify the pinned login before use.
- [Login succeeds as cancellation arrives] → Distinguish pending authorization from optional listing and check observed publication.
- [Unapproved background work] → Keep disabled providers unavailable through shutdown and transfer only the current checked login binding.
- [First prompt is lost or accidentally sent] → Retain refused drafts separately from entries explicitly queued during authorization.
