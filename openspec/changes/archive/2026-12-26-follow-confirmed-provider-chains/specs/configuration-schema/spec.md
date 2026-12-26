## ADDED Requirements

### Requirement: Declare an ordered fallback chain

The effective configuration MAY declare `provider_chain` with two or three provider and model selections, each with optional effort. Each entry MUST name an available provider. The first entry MUST match the actor's effective provider, model and any required initial effort to authorize fallback. Neither a mode nor model output can add an alternative.

#### Scenario: Reject unknown or mixed routes
- **WHEN** a selection names an unknown route or a chain combines Codex and an OpenAI API destination
- **THEN** validation refuses the chain identifying the offending entry without printing credentials
- **AND** protocol and resolved destination identify the service even when the alias is unfamiliar

#### Scenario: Match the first entry
- **WHEN** the chosen provider, model or an explicitly required effort differs from the first entry
- **THEN** the actor keeps its existing selection without activating fallback
- **AND** omitting the chain preserves existing behavior
