# Spec Delta

## ADDED Requirements

### Requirement: Repository references require review before lookup

The workspace manifest MUST distinguish a repository model or effort reference from legacy literal configuration. Parsing and pure configuration inspection MUST perform no configured variable lookup. Review MUST NOT resolve a repository variable. Kuru MUST reject repository interpolation in authority-bearing targets and preserve the separate late binding of credential names.

#### Scenario: A repository selects a model from a variable
- **WHEN** a project layer introduces or changes the spelling of a model or effort reference
- **THEN** earlier approval does not authorize lookup and review identifies the source and written reference

#### Scenario: An environment change could redirect execution
- **WHEN** a repository executable, argument, path, OAuth setting, MCP environment value or endpoint contains a reference
- **THEN** Kuru refuses that value without looking up the variable or starting the configured operation

#### Scenario: A personally configured server also needs checkout approval
- **WHEN** a caller-supplied variable contributes to a language server or another target covered by a workspace claim
- **THEN** a separate step binds the selected value to the reviewed claim by digest and keeps the written reference for display
- **AND** changing the target invalidates the previous approval while supplemental views reuse the captured value

#### Scenario: A credential rotates
- **WHEN** the value of a named credential variable changes without any change to the configured name
- **THEN** the existing authority claim still identifies that name and contains no credential value
