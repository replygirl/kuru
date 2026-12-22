# Design

## Context

The connector builds a permission selector for each projected MCP tool but
discards the mapping when it hands off the tool catalog. A tool payload is
also a potential rewrite value, validated strictly by the existing protocol.

## Goals / Non-Goals

Use a single source of tool identity for hook selection and reporting without
an extra discovery, lock or permission check. Keep permission and process
authority separate from filtering.

## Decisions

- Reuse the catalog's selector map for the duration of a speaking operation.
  A fresh route lookup after dispatch could lose the identity of a tool that
  disconnected. Never parse a provider-facing hash or tool description.
- Put the selector next to the payload. Putting it inside would break a hook
  that echoes its payload as a rewrite and allow attempts to replace metadata.
- Select while iterating the configured commands, after enumeration and before
  admission. Building a smaller list first would renumber observations.
- Use one table with `tool` and optional `alias`. A combined string would
  need escape rules for MCP names containing punctuation.

## Risks / Trade-offs

- Strict consumers may validate whole requests. Document the optional MCP
  request field and exercise a payload round-trip against a real hook.
- A matcher could change unrelated workspace approval digests. Omit absent
  matchers from serialization and verify changed and unchanged manifests.

## Operational surface

Selection is local to reviewed hook commands on the current host. There are
no new network listeners, runtime dependencies, credentials or worker limits.
Configuration errors identify the affected event and position without
printing the possibly sensitive command.

## Integration contract

Kuru supplies a single JSON request to each launched command. The optional
`mcp` permission selector identifies the offered alias and original name.
The existing payload and decision shapes remain unchanged. Native tests run
real subprocesses against a scripted provider and local MCP fixtures.
