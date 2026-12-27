## Context

The existing catalog stores checked tools per enabled server. Live and cached discovery share the workspace trust decision, credentials, retained root and alias. The CLI and terminal render the same catalog through JSON.

## Goals / Non-Goals

Include resources and prompts as inspectable metadata, with distinct typed permission inputs. Preserve the current tool request and refresh contract. This step does not fetch bodies, interpret templates, subscribe to individual resources, change the MCP server, advertise new client capabilities or grant new model tools.

## Decisions

Use a small negotiated capability set, shared cursor/page limits and exact method selection on both transports. Route all three list-change notices through the per-alias dirty flag. Check resource URIs and prompt names before publication. Accept opaque URI schemes, keep query punctuation literal and reserve only `*` as a wildcard in permission rules. Do not interpret addresses as local paths.

Keep projections typed and drop unrecognized metadata. Bind the private cache to the current authority and advance its schema. Reuse the existing record byte cap. Keep stale views separate from enabled routes, preserve safe tool retention and avoid replaying incompatible records.

## Risks / Trade-offs

A failing advertised list can degrade its own server. Avoid accepting malformed partial listings as live. Capping pages, items and bytes prevents oversized listings from crowding out unrelated aliases. Treat endpoint metadata as untrusted text in terminal and cache.

## Integration contract

On the four supported handshake revisions, read the server capabilities and request each supported list with its own cursor. Reuse initialized stdio and Streamable HTTP, cancellation, timeout and cleanup. Require at least one supported surface, retain existing authority checks and refuse disabled aliases before contact. No RPC pin or schema migration for project memory.

## Operational surface

After trusting a configured alias, inspect `kuru tools` or `/tools` for named resources and prompts, URI and argument metadata. Errors remain scoped by alias. Configure a permission rule by resource address or exact prompt name. Inspecting a listing sends no read or prompt invocation.
