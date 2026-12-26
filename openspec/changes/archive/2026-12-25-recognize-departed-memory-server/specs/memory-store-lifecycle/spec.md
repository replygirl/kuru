## MODIFIED Requirements

### Requirement: Checked stale endpoint recovery

An open SHALL treat a published memory endpoint as unavailable when its authenticated SQL connection is reset before the identity-verification callback begins, or when the check loses its connections and the published port then refuses a new one. A writable open SHALL then continue through the existing lifecycle lease and owned server startup path.

#### Scenario: Check a previous endpoint before reuse
- **WHEN** a process encounters a service endpoint that may be stale
- **THEN** Authentication rejection, project or instance mismatch, data-directory mismatch, SQL protocol or database errors, a lost connection to a port that still accepts or does not answer, and every other endpoint result MUST remain terminal under their existing diagnostics and ownership rules.

#### Scenario: Reaped endpoint resets before authentication callback
- **WHEN** an owned fixture accepts the raw published-endpoint probe and resets the following SQL authentication connection before the identity callback begins
- **THEN** a writable open acquires the existing lifecycle authority, starts its owned server and reopens the same committed state without weakening any identity or data-directory check

#### Scenario: The server stops during the check
- **WHEN** a server accepts the login and stops before or after the identity queries, and its port then refuses connections
- **THEN** the endpoint counts as unavailable, and a writable open starts its owned server only after it holds the lifecycle lease

#### Scenario: Endpoint failure crosses the recovery boundary
- **WHEN** endpoint authentication, protocol, SQL, identity or data-directory verification fails, or a connection is lost while the port still accepts or does not answer
- **THEN** the open returns the original failure and does not classify the endpoint as unavailable or start a replacement server
