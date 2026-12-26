# Proposal

## Why

A user can inspect resources and prompts offered by a trusted server but cannot consume the listed text. A generic MCP call would let a part invoke a prompt or ask for an unlisted address. Each operation needs a checked identity, an independent permission decision and the same redaction and cleanup as other tools.

## What Changes

- Offer native resource listing and reading when a live workspace catalog has resources. Filter denied addresses from actor-facing metadata.
- Allow explicit human prompt retrieval through a separate connector entrypoint, validating declared string arguments and treating returned messages as untrusted plain text.
- Check authority before any selected fetch. Preserve cancellation, alias ownership, terminal outcomes and the no-retry rule.
- Document the tools and verify both transports with isolated native fixtures.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `provider-tools` specifies bounded alias-attributed text retrieval and permission outcomes.
- `mcp-catalog-controls` specifies native resource offers on active discovery and list changes.

## Impact

Connector catalog and call dispatch, direct CLI resource invocation, runtime offer verification and documentation. The following interactive change owns resource references and prompt commands. No inbound server methods, schema or wire changes.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
