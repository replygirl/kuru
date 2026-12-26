# Design

## Context

The snapshot already orders sources, validates managed locks, keeps leaf origins and limits when references can be resolved. Project preferences use independent provider names. The connector and several callers still recognize the string `responses` directly.

## Goals / Non-Goals

Use this existing pipeline and trust boundary. Keep the manual route selection separate from per-part subscription choices. Avoid a second credential store, second configuration reader or package loading mechanism.

## Decisions

- Normalize the built-in Responses aliases while reading each layer. Normalizing one final table would lose same-layer conflicts and precedence. Check repeated typed assignments as one layer.
- Validate literal section data and reference syntax early. Delay completeness checks until fields have merged. Fully deserializing isolated sections as ready clients would reject valid partial overrides.
- Centralize protocol selection in core and pass a checked connection to the existing factory. Matching names at every call site would silently classify a new connection as demo or overlook workspace review.
- Keep one informational diagnostic for unselected providers. Per-route findings would disclose configured names or vary with their count.

## Risks / Trade-offs

- [Inert configuration activates] → Capture references for validation but only expand the selected target after its applicable approval.
- [Legacy users change routes] → Test the original paths and the equivalent nested spellings through the same locks and real command.
- [Unknown services appear verified] → Bind catalog metadata to the actual protocol and endpoint. Preserve unknown capabilities.

## Operational surface

The existing native binary and terminal select a route through configuration, typed assignments or the provider flag. No new listener, process, provider library or account store is needed. Each named Responses route requires its own explicit environment variable name. Existing concurrency, retry and payload limits still apply.

## Integration contract

Only the connector builds model catalog and Responses HTTP requests. Fixtures use isolated loopback roots, distinct fake bearer tokens and captured request paths. Section names follow the existing alias rule. Nothing in a named route may configure subscription authentication.
