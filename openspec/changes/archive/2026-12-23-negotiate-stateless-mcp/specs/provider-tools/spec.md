## MODIFIED Requirements

### Requirement: Standard protocol adapters

Kuru SHALL negotiate and call namespaced MCP tools over stdio and Streamable HTTP and communicate over the documented A2A JSON-RPC subset. Automatic ancestor MCP and external-agent configuration MUST receive matching workspace approval before discovery, process creation, connection, advertisement or invocation. MCP close MUST end command admission before publishing confirmed cleanup and return the same confirmed completion on later closes.

#### Scenario: Unresponsive protocol peer
- **WHEN** a protocol peer fails to respond
- **THEN** the call fails within its timeout and the harness remains usable.

#### Scenario: Pending configured transport
- **WHEN** automatic ancestor configuration supplies a stdio MCP, HTTP MCP or
  external agent without matching approval
- **THEN** Kuru starts no stdio child, opens no configured connection, and does
  not advertise the external agent.

#### Scenario: Repeated close after confirmed cleanup
- **WHEN** confirmed MCP cleanup publishes its first close result and a caller
  immediately requests close again
- **THEN** command admission is already closed and the later call returns the
  same confirmed completion without waiting for an abandoned command.

### Requirement: Request-scoped MCP event stream recovery

For handshake revisions Kuru SHALL accept empty priming events and resume an interrupted Streamable HTTP response by GET to the same endpoint with the latest committed `Last-Event-ID`, authorization, static, session and version headers. Kuru MUST NOT follow redirects, repeat the originating POST or increase the response byte limit across reconnects. Retry waits MUST honor server milliseconds, remain cancellable and stop after three consecutive GETs without cursor progress.

#### Scenario: Primed tool response disconnects

- **WHEN** a handshake server disconnects after a completed event ID and before the matching response
- **THEN** Kuru waits only the requested retry interval, resumes with the committed cursor, answers server requests as before, and returns the matching result after exactly one tool POST

#### Scenario: Cursor cannot advance

- **WHEN** the stream ends without a usable cursor, exhausts resume attempts, exceeds the shared byte limit or is cancelled
- **THEN** recovery ends with no further request and no replay of the originating operation

#### Scenario: The endpoint replays earlier events

- **WHEN** a resumed body ends at a cursor already used for this response, even after several intermediate events
- **THEN** Kuru counts that GET toward the stall limit and resets the count only for a previously unused resume cursor

## ADDED Requirements

### Requirement: Recognize and call stateless MCP servers

Kuru SHALL select the revision per admitted server without a configuration switch. A stateless client MUST carry its protocol version, identity and capabilities on every request, omit initialization, roots, sampling and session state and check the result type. Cancellation MUST close the HTTP response or signal the in-flight stdio request ID. A lost response MUST NOT replay a call or falsely settle an effect.

#### Scenario: A dual-era or modern peer answers discovery

- **WHEN** a server advertises support for 2026-07-28
- **THEN** the client uses per-request metadata, no handshake, no session and no unsolicited GET or DELETE, including on repeated listing and tool use.

#### Scenario: A handshake peer receives a probe

- **WHEN** stdio returns an unrecognized error, exits or falls silent, or an HTTP client error other than 401 or 403 lacks a recognized modern refusal
- **THEN** the client uses the existing handshake. It recognizes all four earlier revisions, keeps the choice for the active peer and can check it again when no longer valid. Silence follows the ordinary inactivity rule. After an exit, Kuru confirms cleanup and starts the same command only once more, without a probe.

#### Scenario: Incompatible versions

- **WHEN** discovery or a recognized unsupported-version refusal offers no compatible revision, including no handshake revision that Kuru supports
- **THEN** Kuru reports the incompatibility and safe offered versions on that alias, without treating a modern error as permission to initialize.

#### Scenario: A response ends before confirmation

- **WHEN** a stateless HTTP response breaks before the tool result, even after an SSE identifier
- **THEN** Kuru reports the outcome as unknown without resuming or resubmitting. A later explicit listing can start afresh.

#### Scenario: A caller stops work

- **WHEN** a stateless operation is cancelled
- **THEN** a waiting HTTP body is dropped or the owned stdio worker sends the matching cancellation notice and retains cleanup. An unconfirmed external effect remains uncertain.
