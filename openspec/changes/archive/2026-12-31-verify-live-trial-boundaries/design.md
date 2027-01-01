# Design

## Context

Task effects and public observations are separate evidence. Tool paths can include dot components, and notes queries are intentionally private. Each Flex call is reserved before transport, but a parsed HTTP success alone cannot demonstrate service, usage or completion.

## Decisions

Compare path components and check chronological settled events without inspecting private queries. Hold a pending reservation until validated completion. An error or cancellation closes further admissions while allowing already dispatched calls to settle. A run can only advance with positive, completely settled usage.

## Integration contract

The fixed Responses transport accepts completed Flex responses for the requested model or its dated snapshot with bounded integer input and output usage. Loopback fixtures exercise these same fields and malformed replies. The evaluation driver owns reservations and handles a rejected or interrupted response. No endpoint or key changes.

## Risks / Trade-offs

Transient service interruptions can shorten a run. Retain all reservations and emit an incomplete grade for review, without retries or an automatic change of tier. An ordered successful search demonstrates the recovery step but cannot prove the contents of a private query.
