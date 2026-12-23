# Spec Delta

## MODIFIED Requirements

### Requirement: Strict layered presentation configuration

The parser and published schema SHALL describe the same `ui.theme` names,
including the automatic choice and syntactically valid user names, and
finite `ui.palette` roles with #RRGGBB values. Unknown UI fields, roles and
malformed values MUST fail bounded validation. Native resolution MUST reject
missing themes. Layer precedence, invocation overrides, leaf provenance and
managed constraints apply. Styling grants no authority and saves no preferences.

#### Scenario: Layered theme override

- **WHEN** ordinary files select one theme and an explicit local or typed invocation override selects another
- **THEN** the invocation uses the final theme with its correct provenance, while enforced managed constraints remain effective.

#### Scenario: Invalid presentation settings

- **WHEN** a selector, semantic role or RGB color is malformed
- **THEN** the schema and parser reject it. A valid user name with no matching file is diagnosed before presentation without revealing unrelated values.

## ADDED Requirements

### Requirement: Captured user palettes

Kuru SHALL capture a bounded catalog of checked user TOML theme files
from the user configuration directory. Each palette MAY inherit a built-in
base and override named roles. Unknown fields, malformed colors and
unreadable files MUST produce bounded diagnostics identifying the file
and failing entry when available. Workspace and private state files MUST
NOT be discovered or opened as palettes.

#### Scenario: Immutable named theme

- **WHEN** a user theme file changes after capture
- **THEN** selection and preview use the captured colors until a new invocation. Inline role overrides still take precedence.

#### Scenario: Unsupported file

- **WHEN** a user palette has an invalid entry or its file cannot be opened safely
- **THEN** Kuru identifies the offending source, refuses to use it and leaves the terminal restored.
