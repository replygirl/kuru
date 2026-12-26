## ADDED Requirements

### Requirement: Recognize the native image selector

The versioned schema and native parser SHALL accept `image_read` as a native file selector with optional checked path rules, distinct from `file_read`.

#### Scenario: A project diagram rule

- **WHEN** a project allows `image_read` for a matching project path
- **THEN** both schema and parser accept the rule, and ordinary workspace trust still applies to automatic configuration

#### Scenario: A near match

- **WHEN** a native selector uses an unknown spelling for this tool
- **THEN** both reject the rule
