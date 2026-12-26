## ADDED Requirements

### Requirement: Reviewed MCP roots

For a negotiated version with roots, the client SHALL answer an associated `roots/list` request with only the reviewed workspace as a file URI. A workspace within Kuru's private state MUST yield no roots. Standalone requests and sampling MUST NOT expose root or model data. A root conveys no additional local tool permissions.

#### Scenario: Associated request

- **WHEN** a trusted stdio or HTTP server asks for roots while fulfilling a request in an ordinary workspace
- **THEN** the reply names exactly the checked workspace, including correct URI escaping, and no parent or private state location.

#### Scenario: Private or unavailable root

- **WHEN** the workspace falls within private application data or no longer has its captured identity
- **THEN** no workspace name is returned.

#### Scenario: Idle peer

- **WHEN** a server requests roots or sampling outside any associated exchange
- **THEN** the client refuses the request and sends no local data.
