# Design

## Context

Model choice spans a layered file view, saved preferences, catalog selection and terminal commands. The saved pair follows its stable part ID. The active name can be known only after the mode and its roster are loaded. Before catalog discovery a managed automatic selection has no concrete ID yet.

## Goals / Non-Goals

Honor the effective layers, report actionable refusals, and preserve checked provider and effort restrictions. Keep the existing provider boundaries, configuration syntax and memory format.

## Decisions

Resolve part choices where the ID and unique name are both known. Preserve a lower saved model through a higher effort-only override. Recheck the concrete managed model when discovery resolves it. Parse reserved terminal syntax before any project choice can be saved. Keep literal values reachable through the existing escape. Preserve the provider's public diagnostic when a model choice fails.

## Risks / Trade-offs

Deferring an unresolved ID could mask an actual conflict. Exercise both matching and conflicting choices through admission, keep other constraints active and reject mismatches before dispatch. Check command errors against the saved preferences and run the existing fallback cases.

## Operational surface

The same terminal, startup and runtime paths continue to own the choices. All fixtures use isolated preferences and scripted providers. No new services, credentials or privileges.

## Integration contract

Configuration selects pairs, the runtime binds them to active part IDs, and the terminal persists only valid choices through the existing session. A lookup or refusal has no write effect. The service envelope and session format stay unchanged.
