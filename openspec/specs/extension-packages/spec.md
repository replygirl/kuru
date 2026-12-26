# extension-packages Specification

## Purpose

Allow a person to review, enable and withdraw bounded declarative contributions without granting tool access or changing existing session history.

## Requirements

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

### Requirement: Activate checked user extensions

Kuru SHALL provide enabled package skills, commands, themes and declarative modes to their existing consumers as user input. It SHALL enforce the ordinary validation, scope and precedence rules and SHALL withhold changed or unapproved installed material.

#### Scenario: Use a reviewed declaration

- **WHEN** a new invocation captures its configuration after installation
- **THEN** it can discover and use each accepted declaration through the native catalog

#### Scenario: Workspace precedence

- **WHEN** a reviewed workspace supplies a skill with the same name
- **THEN** the project skill takes precedence under the ordinary workspace review

### Requirement: Manage packages without touching memory

Users SHALL be able to list, inspect, update, disable and remove packages without opening a provider or mutating session state. The documented package format SHALL follow semantic versioning. Breaking changes MUST be described in release notes.

#### Scenario: Withdraw contributions

- **WHEN** a user disables or removes a package
- **THEN** later launches no longer receive its contributions
- **AND** prior sessions and retained history stay intact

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
