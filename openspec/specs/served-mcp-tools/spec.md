# served-mcp-tools Specification

## Purpose
A person can make a project's pool available to another MCP client by launching Kuru over stdio. The server exposes a bounded public view of membership under the same workspace and permission checks that protect ordinary use.

## Requirements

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

### Requirement: Served public turns

An authorized `ask_pool` request SHALL use one ordinary controlled turn with an optional part as explicit target. Trust, session ownership, journal, hooks, limits and independent nested permissions MUST apply. Only the final public answer, speaker identity, session and turn IDs, response outcome, limit status, usage and any explicit output truncation status may be returned. Errors MUST omit private detail.

#### Scenario: Continuation across clients

- **WHEN** a client asks a question and a later authorized call supplies its resulting session ID
- **THEN** the second call continues that session in the reviewed workspace, a call without an ID starts a separate one and an already driven session cannot be taken over

#### Scenario: No authority to act

- **WHEN** a client lacks a matching permission or tries to supply an approval in its arguments
- **THEN** no session or turn is opened and the client cannot promote its own action

#### Scenario: Cancellation after admission

- **WHEN** the client cancels a turn or disconnects while it is active
- **THEN** the runtime settles the admitted work, retains its journal outcome and releases the session driver before the server exits or accepts replacement work

### Requirement: Attributed outside delivery

The independently permissioned `remember` tool SHALL hand a bounded message only to the active part or relationship named by the caller in the selected conversation's reviewed mode. The recipient's history, input and exported memory MUST retain the outside origin and the client's declared display name. Client identity MUST NOT confer any permission. The tool MUST leave all notes and unrelated histories unchanged.

#### Scenario: Recipient receives a message

- **WHEN** an authorized client names an active recipient
- **THEN** only that recipient receives the untrusted outside message in the selected conversation and may decide what to keep with its own tools

#### Scenario: Refused delivery

- **WHEN** permission, workspace trust or a valid active recipient is missing
- **THEN** the server discloses no private state and makes no delivery

#### Scenario: A file mode is missing or has changed

- **WHEN** the selected mode, composition or recipient history no longer matches a reviewed and stored definition
- **THEN** new mail is refused before any delivery and a known exact acknowledgement remains recoverable

### Requirement: Recoverable delivery acknowledgement

A delivery and its journal evidence MUST commit together. The public result SHALL confirm only a known delivery and identify the conversation. An unresolved result MUST NOT be treated as successful. Reusing a delivery identifier within its conversation SHALL require the exact original request and MUST NOT append a duplicate.

#### Scenario: Reply lost

- **WHEN** the client retries a committed delivery with the original identifier, client label, recipient and text
- **THEN** the client can recover its acknowledgement and the recipient still has one copy

#### Scenario: Identifier reused with different contents

- **WHEN** a different request uses an already committed delivery identifier in the same conversation
- **THEN** the request is refused without altering or disclosing the original
