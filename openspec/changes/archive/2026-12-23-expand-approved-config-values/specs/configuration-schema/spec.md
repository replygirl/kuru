# Spec Delta

## ADDED Requirements

### Requirement: Bounded environment references in configuration

Kuru SHALL expand eligible final string values once at activation, after source selection. It MUST preserve written references for inspection, validate expanded values, and keep credential names reserved across layers. It MUST refuse substitutions in policy and variable-name fields.

#### Scenario: An invocation replaces an earlier reference
- **WHEN** a later layer or typed override supplies a model, effort, path, endpoint, argument, executable, OAuth client setting or MCP environment value
- **THEN** only effective values require a lookup and all enforce the usual semantic checks and managed constraints

#### Scenario: Unset, empty, escaped and invalid references
- **WHEN** a user writes `${NAME}`, `${NAME:-fallback}` or `$${`
- **THEN** a present value including empty text wins, only absence selects a default, and the escape emits a literal opening
- **AND** malformed syntax reports the escape and a missing value identifies the variable and source before dependent effects

#### Scenario: One missing server setting
- **WHEN** an active MCP or external agent alias references an unset variable
- **THEN** other aliases remain usable, the unavailable alias reports the error locally and disabled aliases require no lookup

#### Scenario: A credential variable is referenced from another field
- **WHEN** any layer names a credential variable and another field references it
- **THEN** Kuru refuses the reference before loading that value or starting the configured process

#### Scenario: A diagnostic or inspection shows an expanded setting
- **WHEN** a user inspects written configuration or receives a failure involving a reference
- **THEN** the reference remains inspectable and diagnostics, logs and saved records omit the resolved content
- **AND** only documented nonsecret model and effort choices appear as effective user-facing settings
