## ADDED Requirements

### Requirement: User choice for new project memory
The parser and published schema SHALL describe `memory.seal_new` as a boolean defaulting to false. Only the user configuration file MAY set it. When enabled, newly initialized project memory including legacy imports MUST start sealed or be refused. Ordinary opens SHALL preserve existing stores. Restoring a native backup SHALL retain its source protection and key identity.

#### Scenario: Repository override
- **WHEN** an automatic, local, explicit, managed or invocation layer attempts to set the choice to either value
- **THEN** parsing refuses the setting even if another layer would supersede it

#### Scenario: Existing plain project
- **WHEN** a user turns the creation setting on after a project already exists
- **THEN** opening that project leaves it unsealed without a native keychain request
