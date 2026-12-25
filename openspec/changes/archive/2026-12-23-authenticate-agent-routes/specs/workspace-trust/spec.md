## ADDED Requirements

### Requirement: External agent header authority

An automatic endpoint or static header reference SHALL require approval of the complete effective agent route before activation. The permission service MUST bind the alias, endpoint and header references to the immutable configuration and require fresh approval when their authority changes.

#### Scenario: Combined layers

- **WHEN** an endpoint comes from one layer and a header reference from another automatic layer
- **THEN** trust review binds both and describes the authority without resolving the value
- **AND** a changed reference invalidates the earlier trust and permission evidence

#### Scenario: Alias permission refusal

- **WHEN** the reviewed call is denied or unattended approval is required
- **THEN** no card or message request is sent and no credential is resolved.
