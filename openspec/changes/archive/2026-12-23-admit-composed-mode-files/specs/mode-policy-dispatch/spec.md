# Spec Delta

## ADDED Requirements

### Requirement: Select a reviewed composition

The captured mode catalog SHALL resolve a flat composition only after checking all member definitions and declared precedence. A partial member MUST be inspectable and unavailable as a standalone mode. Selection and resume MUST validate the saved combination before work. A mode change SHALL take effect between turns. The terminal and CLI MUST make the members, decisions and unavailable definitions discoverable.

#### Scenario: Saved precedence changed
- **WHEN** a member file is missing or the captured policies differ from the selected combination
- **THEN** Kuru refuses the affected launch before writing membership or dispatching a provider and keeps the conversation available for inspection.

#### Scenario: Select between turns
- **WHEN** a person chooses a composition and later leaves it
- **THEN** each turn uses one reviewed profile and the public transcript remains continuous.
