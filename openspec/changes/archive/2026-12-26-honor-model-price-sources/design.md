# Design

## Context

The model catalog enriches advertised limits and capabilities by route. The runtime also needs metadata for explicit models when a listing is absent. Per-invocation prices and the operational ledger already survive session changes.

## Goals / Non-Goals

Use the same resolution for live listings and request admission. Keep the bundled catalog, transport adapters, memory reader and user settings separate. This change adds no protocol for model inference, connection fallback, price fetching or new database table.

## Decisions

- Merge typed partial model declarations as ordinary configuration leaves. A second parser would miss section overrides, managed constraints or validation of an inactive section.
- Resolve a price schedule as a whole after validating bounded decimal fields. Combining cache rates from another source could misrepresent what the selected provider advertised.
- Fill an absent window, output ceiling and named capability only when compatible with higher-priority facts. Preserve the built-in general fallback for an unresolved window. Treat an assumed list of efforts as guidance so future explicit values remain usable.
- Store additive price bases on the existing invocation. Re-resolving earlier usage against today's settings would silently change totals. Extend the service pin and keep older rows decodable.

## Risks / Trade-offs

- [Configured facts masquerade as verification] → Only the bundled catalog supplies a dated citation. The terminal labels the new estimate sources and points to a breakdown for mixed totals.
- [New capability grants tool access] → An explicit negative capability narrows offers. Ordinary permissions and destination checks remain responsible for access.
- [Implicit account availability] → Leave discovery order and membership unchanged. Check absent listings against an explicitly selected model separately.

## Operational surface

Kuru displays costs locally in its existing terminal. It adds no server, network requests, credentials, dependencies or supported target changes. The native fixtures use temporary data, a numeric loopback listener on a kernel-selected port and fake credentials passed only to the child process.

## Integration contract

The selected API catalog consumes optional checked scalar fields from the existing JSON model records. The client preserves model identifiers verbatim. The managed memory owner retains the existing invocation JSON and versioned private endpoint. The newer protocol carries two extra price bases and optional subtotals. Old records omit the added fields. The protocol fixture pins the reviewed wire shapes and the terminal test checks local rendering over that boundary.
