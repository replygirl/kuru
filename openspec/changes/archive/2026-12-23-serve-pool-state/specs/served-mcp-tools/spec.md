## ADDED Requirements

### Requirement: Bounded MCP server over stdio

Kuru SHALL expose an explicitly launched stdio server supporting the existing handshake revisions and the 2026-07-28 per-request protocol. It MUST support discovery for that revision, reject missing or unsupported versions, advertise only implemented available tools and keep stdout exclusive to bounded protocol frames. Cancellation or shutdown MUST stop admission and drain admitted work.

#### Scenario: Self-describing client

- **WHEN** a valid per-request client discovers tools or calls an available tool without initializing first
- **THEN** the server replies in that revision without requiring a handshake and validates subsequent requests independently

#### Scenario: Incompatible protocol

- **WHEN** a request specifies an unsupported revision
- **THEN** the server returns the protocol version error, naming its supported versions without dispatching

#### Scenario: Initialized client

- **WHEN** a client negotiates a supported earlier revision and completes initialization
- **THEN** the server honors discovery and calls on that channel until disconnect or termination

### Requirement: Public pool inspection

An authorized `pool_state` request SHALL return only a bounded list of parts with IDs, public names, roles and active flags plus relationship kinds and member IDs for the selected mode. No provider request, turn, session creation, private material or note write is permitted.

#### Scenario: Cold workspace

- **WHEN** a client inspects a project without existing memory
- **THEN** it receives declared membership without creating a session or database

#### Scenario: Existing pool

- **WHEN** an authorized client asks for current membership
- **THEN** the view distinguishes active and archived members while omitting activation, histories, reasoning, instructions, notes, credentials and private state
