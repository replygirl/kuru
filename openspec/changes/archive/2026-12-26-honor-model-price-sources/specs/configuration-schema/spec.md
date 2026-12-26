## ADDED Requirements

### Requirement: Per-model assumptions under named providers

The parser and schema SHALL support a bounded `models` map keyed by exact model IDs within provider sections. They SHALL check optional positive limits, effort names, boolean tool support and decimal USD-per-million price strings. A declaration supplies assumptions only for that provider and SHALL NOT select a model or grant a tool.

#### Scenario: Partial overrides and punctuation in IDs
- **WHEN** a file declares limits and prices for a model with a period in its name and a later layer overrides its output rate
- **THEN** the input rate and compatible limits remain in effect for that exact name, and another provider with the same model ID receives none of these values

#### Scenario: Unselected section has malformed facts
- **WHEN** a provider contains an invalid effort, unknown field, invalid rate or a maximum output above its context window
- **THEN** loading fails even if the section is inactive
- **AND** a merged price declaration missing the input or output rate fails before provider activation
