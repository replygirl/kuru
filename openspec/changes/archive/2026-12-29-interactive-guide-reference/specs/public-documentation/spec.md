# Spec Delta

## ADDED Requirements

### Requirement: Local keyboard reference filter
The commands reference SHALL let readers find terminal keys and slash commands by key, command name or action on the page. It MUST retain the complete reference for static readers.

#### Scenario: Narrow and recover
- **WHEN** a reader types a shortcut, command or description and then clears the filter
- **THEN** matching entries and an explicit empty state for no matches appear locally, clearing restores the complete reference, and the site-wide search remains independent

### Requirement: In-place installation choices
The installation guide SHALL offer keyboard and pointer selection of the documented release installation methods. Each choice MUST show its own prerequisites and copyable commands while preserving direct access to the full instructions.

#### Scenario: Change method
- **WHEN** a reader changes from one installer to another
- **THEN** the selection, summary, copy target and instructions link agree with the chosen method without leaving the page

#### Scenario: Read without scripts
- **WHEN** a reader visits an installation section directly without running client scripts
- **THEN** the full instructions and commands for that method remain available at the existing heading
