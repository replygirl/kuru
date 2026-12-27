# Design

## Context

The platform already owns exact account lookups, generation checks, desktop availability and noninteractive access for subscription credentials. Messaging requires a separate fixed service with the same lock and error boundaries.

## Goals / Non-Goals

Reuse the native item envelope and preserve all existing service identities. Transport validation, account digest selection, serialization locks and credential setup commands are caller concerns.

## Decisions

1. Add a closed gateway service with its own name and byte marker. A caller-supplied service string would allow arbitrary access to unrelated native records.
2. Select the fixed service before opening a noninteractive backend. A shared account namespace would let a credential intended for one adapter address an unrelated item.
3. Pass the service through Linux reservation, lookup, previous-generation checks and labeling. Using a different label alone would leave the wrong account selector and incompatible on-disk evidence.
4. Refuse an unavailable native facility for this API. An automatic file fallback could leave persistent plaintext in an unintended location.

## Operational surface

The credential facility is opened only when explicitly requested. No existing sign-in or account migration is triggered. Native test operations use the dedicated fixture service and randomly scoped opaque accounts only.

## Integration contract

The private caller supplies an opaque account digest and serializes mutations with a local lock. Linux uses the existing Secret Service connection and encrypted secret exchange. The macOS and Windows backends retain their checked native error classification. Each platform keeps the existing maximum single-item size.

## Risks / Trade-offs

- [Unexpected unlock dialog] → Route both prompt-free services through existing platform restrictions.
- [Interruption or namespace crossover] → Exercise same-account separation, stale generations and native fixture cleanup, including the Linux reservation marker.
- [Unavailable desktop] → Return a typed failure without searching any other service or writing files.
