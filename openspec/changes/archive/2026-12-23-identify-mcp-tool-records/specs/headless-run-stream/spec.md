## ADDED Requirements

### Requirement: Retain MCP identity on projected statuses

A public run stream reporting an identified MCP call SHALL include its alias and original name with its unique provider-facing name. Unidentified calls SHALL omit this additional field.

#### Scenario: Known and ordinary tools

- **WHEN** a headless turn contains both identified and ordinary calls
- **THEN** only the identified status includes its corresponding MCP object.
