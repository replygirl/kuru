## ADDED Requirements

### Requirement: Review and route package programs

Kuru SHALL validate every hook and MCP server declaration before review and show each command with its arguments or endpoint. The review SHALL explain that programs run with the person's authority, including access beyond the declared endpoint. Only enabled, unchanged packages SHALL contribute through the ordinary configuration, validation, launch, hook and permission paths.

#### Scenario: Explicit authority

- **WHEN** a person inspects proposed executable content
- **THEN** all commands and endpoints are visible before confirmation
- **AND** no package program starts during management or gains tool permission from installation

#### Scenario: Explicit server or hook already present

- **WHEN** an explicit layer supplies the same alias or event
- **THEN** no fields of the package definition are merged into that layer's definition

#### Scenario: Executable contribution is revoked

- **WHEN** the package is disabled, removed or has changed
- **THEN** a new capture no longer supplies those definitions
