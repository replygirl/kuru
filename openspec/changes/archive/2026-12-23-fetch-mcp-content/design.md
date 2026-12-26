## Context

The MCP client already negotiates typed listings per alias, saves non-authoritative display metadata, tracks list updates and invalidates stale routes. ToolHost owns the shared permission evaluator and redaction policy. Direct tool commands normally discover every alias before calling.

## Goals / Non-Goals

Allow checked text retrieval from an existing resource or prompt. Give parts native resource tools under their existing workspace capability. Keep prompt invocation confined to an explicit user operation. Leave interactive composition, elicitation, sampling, multimodal input, per-resource subscriptions and new protocol revisions outside this change.

## Decisions

Bind each body to a configured active alias, exact stable identity and the live listing checked under that alias's gate. Run the normal selector decision before opening a server for the operation. Keep alias-only rediscovery for direct selected requests separate from ordinary workspace discovery. A rejected selection never falls back to a generic tool name.

Read textual content only. Check response identifiers and prompt argument shapes before any projection, then project all returned text together so fragments share a redaction boundary. Withhold mismatched, mixed, malformed or oversized content as a unit. Include origin fields and preserve existing hook and receipt treatment for native resource tools.

## Risks / Trade-offs

Reading a resource can contact a remote service. Maintain the existing uncertainty signal through an unconfirmed transport and never replay a body. Limit listing results to a page and avoid extra catalog requests on normal model turns. Return a fixed refusal for unsupported binary output.

## Integration contract

Issue `resources/read` or `prompts/get` only after checking active authority, permission, arguments and exact server listing. Stdio and Streamable HTTP requests retain their invocation hold through settlement, cancellation and shutdown. No client-initiated local path or network access follows a resource URI.

## Operational surface

Inspect `kuru tools`, then use `kuru tool resource_list` for eligible entries or `kuru tool resource_read` with JSON alias and URI. Unapproved headless reads report the existing permission error. The prompt entrypoint remains distinct for a later composer command.
