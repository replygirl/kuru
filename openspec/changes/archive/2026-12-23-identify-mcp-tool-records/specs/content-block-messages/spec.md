## ADDED Requirements

### Requirement: Preserve MCP identity on the admitted tool use

The runtime SHALL capture optional MCP identity on the stored tool use from the checked offer, ignoring conflicting or unsolicited labels. Historical tools without labels SHALL remain readable and provider input SHALL omit this metadata.

#### Scenario: A completion claims another server

- **WHEN** a provider completion includes a fabricated alias on a known MCP name and on a native name
- **THEN** only the checked MCP entry supplies a label for the recorded use.
