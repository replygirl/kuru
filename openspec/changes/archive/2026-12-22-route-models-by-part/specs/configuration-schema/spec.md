# Spec Delta

## ADDED Requirements

### Requirement: Codex selections for individual parts

Kuru SHALL accept bounded Codex model and effort pairs by mode and active part name or stable identity. Parser and schema MUST agree. Remembered pairs use stable IDs and the existing project preference layer. Explicit local and invocation overrides retain precedence. All effective selections including mode defaults and interactive changes MUST respect managed model and effort constraints before activating a conflicting provider choice.

#### Scenario: Later layers and cleared effort
- **WHEN** user configuration, a remembered pair and explicit local configuration select the same participant
- **THEN** the explicit layer wins for that invocation and removing it reveals the remembered pair including any default effort.

#### Scenario: Name reuse and retirement
- **WHEN** an actor retires and a new actor takes its name
- **THEN** the remembered choice follows the old ID through retirement and restoration. An active name selector follows the new holder. An unmatched configured selector is reported and has no effect.

#### Scenario: Managed limits
- **WHEN** an applicable configured, remembered, declared or interactive pair conflicts with a managed model or effort
- **THEN** Kuru refuses the conflicting choice before provider use and preserves the prior saved and active selections.
