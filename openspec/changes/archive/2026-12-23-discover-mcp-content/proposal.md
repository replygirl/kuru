# Proposal

## Why

Kuru requires every MCP server to advertise tools. This excludes servers that only publish documents or reusable prompts and leaves no way to inspect or govern those listings before fetching content.

## What Changes

- Discover bounded resource and prompt descriptions on the same reviewed connections and refresh them with their server.
- Include both kinds in catalog inspection and the private metadata cache. Preserve filtering, failure isolation and fresh route checks for existing tools.
- Add typed permission selectors for an alias and resource URI pattern or an alias and exact prompt. Match explicit denies before approval and default to allow only on an admitted server.
- Document the listing and selector contract. Defer reading bodies, executing prompts and elicitation to their separate changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `mcp-catalog-controls` covers typed content listings, caching and per-alias refresh.
- `configuration-schema` covers selectors for resource addresses and prompts.

## Impact

Connector discovery, private catalog and JSON output of `kuru tools` and `/tools`, configuration parser, permission evaluator, terminal selector descriptions, public schema and guides. No database, memory-service protocol or inbound MCP change.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
