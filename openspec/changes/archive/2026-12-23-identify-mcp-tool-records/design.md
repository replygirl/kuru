# Design

## Context

MCP tool names survive through provider, dispatch and storage as opaque identifiers. Reconstructing server names from prose or a later catalog is unreliable.

## Goals / Non-Goals

Retain bounded, safe metadata through the existing typed paths. Keep permissions, model input, billing and the existing unique name stable. Avoid a side database, new network request or layout migration.

## Decisions

- Project the alias and original name from the checked catalog. Match the offer by exact provider name and discard any identity proposed by the model.
- Retain a small optional object on the tool use for storage and on the admitted call for later projection. Keep it out of provider history and tool input. Missing data stays absent.
- Preserve the public event envelope and old ordinary payloads. Render the same identity on cards and expose a typed field in headless output.

## Risks / Trade-offs

The added bytes count toward existing record bounds. Labels must pass normal redaction and remain tied to the unique tool name at every public projection. An older record can lack a label. Reading it must never consult a replacement server.

## Integration contract

The checked catalog owns the mapping. Private memory message exchange pins the wire change while stored legacy messages decode by default. Runtime events, the TUI and run stream consume a projected copy. No authority or arguments are inferred from displayed text.

## Operational surface

Inspect a tool listing, follow an active MCP call at ordinary terminal widths and check the corresponding recorded events. Missing, invalid or sensitive labels fall back to the existing unique name.
