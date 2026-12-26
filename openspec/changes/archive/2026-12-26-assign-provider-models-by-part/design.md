# Design

## Context

The runtime already settles model and effort at the start of actor work and forwards that selection into nested compaction. Actors currently retain a single provider from startup. Provider catalogs and additional context grants are recipient-specific. Trust and recipient confirmation have independent scopes.

## Goals / Non-Goals

Keep the single-provider hot path and identity resolver intact. Do not add mode-supplied connections, a second preference store, reusable gateway authority or automatic substitutions. Keep named sections outside the configuration returned to actors and tools unless the invocation needs them.

## Decisions

- Capture assignment layers alongside existing choice layers. Later layers take precedence, with stable ID then explicit provider selection breaking ties. A second selector algorithm could let a retired name override a saved ID.
- Validate provider references in core. Bind the assignment and its effective connections in the existing manifest even if automatic configuration contributes only one field. Separate routing authority keeps discovery of the main provider independent.
- Pass a selected connector with each actor work item. Resolve additional providers on demand through a checked application binding. Recreating the actor on a route change could displace accepted work and duplicate transport state.
- Reuse the local account review controls and opaque project decisions. Keep the reply channel private to the local application. A delegated tool review or a model question would confer the wrong authority.
- Bind a provider-dependent tool to the same handle as its issuer. Re-reading the session default at dispatch would allow a model switch or alias to redirect an admitted call.

## Risks / Trade-offs

- [Mixed credentials] → Reuse the existing provider factory, verify recipient identity and preserve transport-specific checks on each operation.
- [Concurrent requests] → Serialize new decisions and reuse approved connections. Cancellation closes the waiting review and a stale answer cannot select a future request.
- [Personal and parent context] → Filter by the checked consumer before projection, including tools and nested work.
- [Catalog latency] → No construction, lookup or approval on behalf of an unused assignment.

## Integration contract

The existing connector protocols and managed memory formats stay unchanged. Tests use isolated provider endpoints and temporary projects, with typed actor IDs from the current mode and UsageBreakdown from the real invocation ledger.

## Operational surface

Use the existing local terminal and plain controls with no new listener, package or secret. Assignments use existing provider configuration and native authentication boundaries. Offline fixtures run against loopback sockets with synthetic credentials and package-owned memory preparation.
