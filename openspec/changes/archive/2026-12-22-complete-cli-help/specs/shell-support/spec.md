## ADDED Requirements

### Requirement: Descriptive command metadata and finite choices

Every visible CLI command and argument SHALL explain its purpose and relevant consequences. Terminal help, completion answers and the installed manual MUST agree on finite choices. Framework descriptions MUST derive their roles from the shipped definition. Structured and multi-identifier operations SHALL provide examples in long help and the manual. These surfaces MUST remain pure.

#### Scenario: Learn a command without opening a project
- **WHEN** a caller requests help, a completion answer or the manual with invalid workspace settings
- **THEN** the command tree provides the declared choices and descriptive help without opening memory or querying a provider
- **AND** the internal completion endpoint remains hidden.

#### Scenario: Use documented inputs
- **WHEN** a caller parses a published example, a mixed-case built-in mode or a provider-specific model or effort
- **THEN** the CLI accepts the established syntax and keeps model and effort open
- **AND** an invalid closed value reports the available choices.

#### Scenario: Add a command
- **WHEN** a visible command or argument lacks a description or a finite input omits its choices
- **THEN** the command-tree check fails and identifies the affected input.
