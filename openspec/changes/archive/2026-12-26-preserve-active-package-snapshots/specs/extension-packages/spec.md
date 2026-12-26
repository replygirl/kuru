# Spec Delta

## MODIFIED Requirements

### Requirement: Review the exact package before activation

Kuru SHALL bound and validate declared package contributions, show the package identity, source, digest and every contribution and require approval for the exact content before installation or update. It SHALL reject unsupported declarations. Installation MUST NOT create permission rules or modify existing grants. Review SHALL disclose the access available through enabled MCP tools under the default policy.

#### Scenario: Digest no longer matches

- **WHEN** the source changes after review and a caller supplies the prior digest
- **THEN** the operation fails without publishing the change

#### Scenario: Explicit approval

- **WHEN** a user approves a valid local package by its presented digest
- **THEN** inspection reports the accepted identity, digest, source and contributions

#### Scenario: Default and explicit MCP policy
- **WHEN** a reviewed package contributes an enabled server
- **THEN** its available tools follow the ordinary MCP default of allowing calls without another prompt unless an applicable rule asks or denies

### Requirement: Review and route package programs

Kuru SHALL validate every hook and MCP server declaration before review and show each command with its arguments or endpoint. The review SHALL explain that programs run with the person's authority, including access beyond the declared endpoint. Only enabled, unchanged packages SHALL contribute through the ordinary configuration, validation, launch, hook and permission paths.

#### Scenario: Explicit authority

- **WHEN** a person inspects proposed executable content
- **THEN** all commands and endpoints are visible before confirmation
- **AND** no package program starts during management and the review explains how the configured permission policy applies on activation

#### Scenario: Explicit server or hook already present

- **WHEN** an explicit layer supplies the same alias or event
- **THEN** no fields of the package definition are merged into that layer's definition

#### Scenario: Executable contribution is revoked

- **WHEN** the package is disabled, removed or has changed
- **THEN** a new capture no longer supplies those definitions

#### Scenario: Disable a server with a permission rule
- **WHEN** an installed package is disabled and its server still has a permission rule
- **THEN** the next launch recognizes the disabled alias and does not make its server available
