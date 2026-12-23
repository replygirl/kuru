# Design

## Context

Endpoint metadata declares the owner's version. Existing clients require the same major and a sufficiently recent minor, then repeat that owner's version. The server also enforces a minimum client minor. Echoing the version defeats that second comparison.

## Goals / Non-Goals

**Goals**

- Identify the client implementation accurately and reject unsupported pairs before the first operation.

**Non-Goals**

- Database format changes, capability negotiation, supporting simultaneous writes by incompatible versions or forced owner replacement.

## Decisions

- Populate the existing hello field from the local protocol constant. Server minimum checks keep working across future minor increments.
- Change the private major once. A minor bump alone still admits a released echoing client. Reuse the existing major mismatch path so the older client can diagnose the problem even when the owner is new.
- Keep the schema check after authenticated acceptance. Schema and protocol mismatches require different evidence.

## Risks / Trade-offs

The first switch needs the last old session to close. Document the upgrade path and verify that a rejected attach does not look like transport retirement. The new protocol changes no stored memory.

## Integration contract

A client trusts a matching endpoint for peer identity only after the existing bounded handshake. It advertises its own version and retains all other binding fields. The server validates the client before session claims. A same-major later owner can already report a typed protocol rejection. No credential or endpoint secret belongs in errors.

## Operational surface

Kuru and its local owner keep their checked private project socket on Unix and private named pipe on Windows. Both ship in the product on the existing supported targets. No new listener, container, secret, credential store or limit. The existing attachment ceiling, handshake size and handshake time limits stay unchanged. The new protocol generation is 2.1. A user with an older live session can finish it or run the matching Kuru version before attaching.
