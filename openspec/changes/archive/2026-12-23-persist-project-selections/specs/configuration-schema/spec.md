## ADDED Requirements

### Requirement: Explicit project effort reset

The parser and published schema SHALL accept boolean false for the top-level effort setting. A missing key inherits the lower layer. False MUST select provider-default effort. A nonempty string MUST keep its provider spelling, including the literal name `default`.

#### Scenario: Three distinct effort choices

- **WHEN** a project sets a named effort and the local file omits effort, sets it to false or assigns the text `default`
- **THEN** the resulting selections are respectively the project effort, no effort argument, and a provider effort named `default`.

#### Scenario: Invalid reset

- **WHEN** the top-level effort is boolean true
- **THEN** validation rejects the value before any provider request.
