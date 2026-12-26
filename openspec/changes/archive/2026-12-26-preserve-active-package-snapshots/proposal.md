# Proposal

## Why

Package selection can fail mid-session when another command replaces the inventory. A disabled server can make an otherwise valid rule prevent launch. The consent prompt omits the default access granted to enabled MCP servers.

## What Changes

Keep verified package snapshots stable for the life of the launch, retain inactive alias identity for validation, and show actual permission defaults and omissions. Cover runtime denials, theme isolation, and bounded inventories.

## Capabilities

### Modified Capabilities

- `extension-packages` clarifies the existing MCP default and disabled server rules.

## Impact

Package configuration, theme and prompt catalogs, MCP rule validation, package review and documentation. No additional execution permissions or expansion of filesystem authority.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
