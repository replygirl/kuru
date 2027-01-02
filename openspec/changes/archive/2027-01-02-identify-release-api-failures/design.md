# Design

## Context

The common GitHub decoder receives only a response and a flag for optional lookups. It cannot distinguish tag creation from draft creation. The client also propagates transport errors that can contain a signed asset URL.

## Decisions

Label requests with static operation names at the call sites where the intent is known. Keep the status on errors and strip request URLs from transport failures. Retain optional 404 handling and treat an unsuccessful response as a stop, including after a possibly applied write.

## Operational surface

The maintainer release CLI runs on the existing runners with the same credentials, timeouts and limits. Test servers bind to loopback on ephemeral ports and accept a synthetic token. No production credentials or publication are needed.

## Integration contract

The existing GitHub REST and GraphQL routes, payloads, status handling and identifier types are unchanged. Exercise a rejection at one method and path at a time in the loopback server. The last recorded call must identify that operation. Only successful exact state permits recovery.

## Risks / Trade-offs

Static labels need maintaining with call sites. They avoid revealing remote content, arbitrary path segments, query strings or tokens, while preserving enough information for a maintainer to investigate a denial.
