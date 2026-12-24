## ADDED Requirements

### Requirement: Served MCP selector parity

The parser and published schema SHALL accept `mcp_server` selectors for the implemented served tool names without a client alias, path or other fields. Unknown names and incompatible forms MUST be rejected.

#### Scenario: Outbound and inbound tools cannot alias

- **WHEN** a rule grants an external MCP client alias bearing the same tool name
- **THEN** it grants no authority to invoke a served tool and cannot be serialized as an inbound selector
