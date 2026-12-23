# Spec Delta

## ADDED Requirements

### Requirement: Optional syntax palette roles

The native parser and published configuration schema SHALL accept comment,
keyword, string, number, type, function, variable, operator and punctuation
in `ui.palette` with the existing RGB validation and layering rules. Omitted
token roles MUST inherit existing theme colors. Unknown roles MUST continue
to fail validation.

#### Scenario: Customize one token

- **WHEN** a user sets only the string color
- **THEN** the syntax theme changes the string foreground alone and resolves all other colors from their existing roles.
