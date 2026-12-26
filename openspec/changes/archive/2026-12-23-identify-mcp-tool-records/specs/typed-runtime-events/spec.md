## ADDED Requirements

### Requirement: Project admitted MCP identity on tool events

The start and settlement events for an identified MCP tool SHALL carry the safe original identity alongside the projected name. Older plain tool events SHALL remain readable.

#### Scenario: Recovered work retains its identity

- **WHEN** an admitted call is interrupted
- **THEN** the public record matches its admitted identity even if discovery is unavailable.
