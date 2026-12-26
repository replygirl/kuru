## ADDED Requirements

### Requirement: Recognizable built-in registrations

Every shipped mode SHALL have a canonical identity across configuration, commands, selection, session storage, the service contract and the public references. The terminal MUST keep unknown identities distinct from all built-ins. An invocation override MUST leave the stored default intact.

#### Scenario: A new built-in joins the inventory

- **WHEN** the core registers a shipped mode
- **THEN** the parser, schema, command choices, picker and wire inventory accept its name
- **AND** the picker, framework guide, command reference and interface reference show its identity
- **AND** a fresh session and its resumed replies use that mode's own members

#### Scenario: Previewing a name the terminal cannot interpret

- **WHEN** a noncanonical or unknown name reaches the view
- **THEN** a neutral label and contour retain the known participants without using a shipped portrait
- **AND** a valid file identity continues to show its own title or identifier

#### Scenario: Inspecting session progress

- **WHEN** the header has room to identify the current session
- **THEN** it shows one turn in the singular and zero or several in the plural
