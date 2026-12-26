# Design

## Context

The full display and the command-specific preflight filter different sets. The latter already includes the provider connection, while the former lost it.

## Decisions

Restore that category in the common full filter. Keep the existing redacted description and source rendering to avoid a second account of the same grant.

## Risks / Trade-offs

- [Privacy] → Exercise both display paths with a synthetic variable, endpoint and credential that must stay out of the display.
- [Scope] → Verify that viewing status makes no request and that changing the approved connection still invalidates the grant.

## Operational surface

The existing local CLI and interactive preflight use the same filter on every supported platform. The test uses isolated temporary configuration and loopback fixtures only. There is no new service, credential, runtime input or external connection.
