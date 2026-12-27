# Design

## Context

Both managed fallback checks and a failed connection wrap the cause in
the same typed error with the participant ID. A fixed UUID takes 36 cells.
The terminal can wrap the reason between “sharing” and “declined”, with
the sidebar in between. The selected model already carries its display name.

## Decisions

Use the resolved label only in those diagnostics. Keep route selection,
receipts, the provider factory and its authority checks bound to exact IDs.
Retain the underlying error, including the service that received no data.

## Risks / Trade-offs

A display name alone can be ambiguous. Model resolution already checks
active names for ambiguity and falls back to the exact ID. Exercise the
actual refusal and provider call counts with existing isolated fixtures.

## Operational surface

The tests run the built CLI on macOS Arm64 PTYs and stock Windows x64
ConPTY. Only the existing loopback issuer, subscription and API fixtures
are used. Their synthetic keys, ports, retries, connection bounds and
application dependencies stay unchanged. No deployment or live account
is needed.
