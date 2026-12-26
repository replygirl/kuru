## ADDED Requirements

### Requirement: One local conversation host

A session host SHALL retain the ordinary exclusive driver, workspace preflight and native lease through all admitted work and cleanup. It MUST release the session as soon as the last client has gone and admitted work has settled. The host SHALL expose only a same-user private endpoint authenticated to the project, session and current host generation. A relay MUST NOT open memory, claim a driver, start a provider or disclose the endpoint secret in public output. A versioned JSON-RPC handshake SHALL precede further calls and lines MUST be bounded.

#### Scenario: Second surface
- **WHEN** a relay attaches by session identity to a live host and later detaches
- **THEN** the relay observes the selected session and the original driver retains its claim.

#### Scenario: Unrecognized client
- **WHEN** a client uses an incompatible protocol, stale endpoint or invalid secret
- **THEN** no session snapshot or activity is disclosed.

#### Scenario: Last client leaves
- **WHEN** the last client disconnects while a turn is admitted
- **THEN** the host settles that turn through the ordinary runtime path and releases ownership promptly.

### Requirement: Recoverable public observations

A host SHALL expose the same ordered public activity and committed answer to attached clients. It MUST provide bounded snapshots and signal missing events on reconnect or lag. A stalled observer MUST NOT block turn progress, settlement or cleanup. Private inputs, unredacted tool arguments, internal reasoning and authorization data MUST remain outside the observer projection. Observation alone MUST NOT grant mutation or approval privileges.

#### Scenario: Slow or returning client
- **WHEN** an observer misses events or reconnects during a turn
- **THEN** an explicit gap and a current snapshot allow recovery, including the last public committed answer when available.

#### Scenario: Public stream
- **WHEN** a host client admits a normal turn with tools and answer progress
- **THEN** observers see ordered public activity and settlement, with no access to the tool inputs or private actor conversation.
