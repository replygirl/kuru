## ADDED Requirements

### Requirement: Explicit language server commands

Kuru SHALL default language servers to off. The configuration and published schema SHALL support an opt-in map of language identifiers to executable commands, arguments and file extensions. Kuru SHALL reject ambiguous extension ownership.

#### Scenario: Explicit language association

- **WHEN** a person configures a command for a language and its extensions
- **THEN** unrelated extensions do not start it and an overlapping association fails validation
