## ADDED Requirements

### Requirement: Clients declare their own protocol

A memory client MUST declare the protocol it implements independently of the discovered endpoint. Both peers MUST reject incompatible protocol generations before any service operation or driver claim. The first generation with this rule SHALL be distinct from all clients that echoed the endpoint version. All existing project, generation, schema and authentication checks remain required.

#### Scenario: A compatible major advertises a later minor

- **WHEN** the client opens a newer same-major endpoint
- **THEN** the hello carries the client's own minor so the owner can refuse it before dispatch

#### Scenario: Earlier echoing client

- **WHEN** a client built with the original echoing handshake discovers a new owner
- **THEN** the advertised major fails that client's existing compatibility check before it sends a hello

#### Scenario: Older owner stays live

- **WHEN** the current client discovers an owner of the previous major
- **THEN** it reports incompatibility without treating the endpoint as abandoned or attempting a takeover
