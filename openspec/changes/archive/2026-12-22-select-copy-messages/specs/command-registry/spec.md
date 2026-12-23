# Spec Delta

## ADDED Requirements

### Requirement: Public copy is an interactive local command

The registry SHALL include `/copy` in help, completion and interactive dispatch.
It MUST accept no arguments and use the same terminal write and feedback as
the keyboard copy action. It MUST NOT submit a prompt or dispatch a tool.

#### Scenario: Copy with and without selection

- **WHEN** the person invokes `/copy`
- **THEN** the explicit selection takes precedence over the latest settled public reply. Arguments produce usage feedback without writing.
