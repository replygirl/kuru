# Proposal

## Why

Today every pre-tool and post-tool command launches for every admitted call.
This spends time and hook budget on unrelated work and gives an MCP hook only
a provider-facing hash to identify what Kuru is about to do.

## What Changes

- Add an optional tool name or glob matcher to each pre-tool and post-tool
  command. Match MCP calls by their server alias and original name.
- Carry the resolved MCP identity alongside the existing tool payload.
  Preserve argument-only rewrites and all permission checks.
- Skip unmatched commands before process launch or budget admission. Retain
  configured ordinals, order and the unfiltered behavior of existing hooks.
- Bind matchers to workspace review, publish the hook protocol with working
  examples and exercise hook behavior on each native test platform.

## Capabilities

### New Capabilities

### Modified Capabilities

- `lifecycle-hooks` — match immutable tool identities and expose MCP metadata.
- `configuration-schema` — validate event-specific hook matchers.
- `workspace-trust` — include tool selection in reviewed hook authority.

## Impact

Changes hook configuration in kuru-core, the connector hook host and tool
catalog, runtime catalog use and tests, the published configuration schema
and public and repository documentation. No database migration, new
dependency, approval type or hook event is needed.

## Surfaces

- [x] interactive — configuration diagnostics and published examples
- [ ] deploy
- [x] integration — command protocol and MCP identities
- [x] agent-behavior — tool admission and observation
