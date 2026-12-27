# Spec Delta

## ADDED Requirements

### Requirement: Route-scoped discovery for Messages services

Model selection for a Messages route SHALL require an explicit configured or remembered model. Discovery SHALL retain service identifiers and advertised effort capabilities. Context measurement MUST run offline and account for the encoded request, including continuation state and an output reserve. A same-named model on another service grants no capabilities or prices.

#### Scenario: Discover a new model

- **WHEN** the service lists an unknown model and a supported effort value
- **THEN** the catalog preserves the identifiers on that route and the selected values reach inference unchanged
- **AND** missing limits use Kuru's conservative context policy without contacting another endpoint

#### Scenario: No model has been chosen

- **WHEN** a Messages inference launch has neither an explicit model nor a remembered choice
- **THEN** it stops before any provider request and identifies the model listing command
- **AND** a later invocation with a remembered model uses that choice

#### Scenario: Measure a growing conversation

- **WHEN** Kuru sizes longer whole-message prefixes with the other request fields held fixed
- **THEN** neither measured bytes nor estimated tokens decreases
- **AND** the adapter applies the selected output cap and refuses an oversized request locally
