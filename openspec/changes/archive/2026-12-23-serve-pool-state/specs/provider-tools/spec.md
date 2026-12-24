## ADDED Requirements

### Requirement: Authority of tools served by Kuru

Inbound MCP calls MUST use their own typed selector and the shared authority, permission and grant service. An unmatched served action SHALL ask. Discovery SHALL omit a denied action. Every call MUST authorize before reaching memory, and a client MUST NOT approve its own request.

#### Scenario: Unattended caller without permission

- **WHEN** a listed tool has no matching permission or saved grant
- **THEN** the unattended call returns a structured permission-required result with the relevant selector and leaves project state unchanged

#### Scenario: Previously authorized caller

- **WHEN** an ask is covered by an applicable grant
- **THEN** execution can proceed under that binding unless an explicit deny applies

#### Scenario: Untrusted project

- **WHEN** applicable ancestor authority has not been reviewed for this workspace
- **THEN** preflight blocks configured access before the server accepts requests
