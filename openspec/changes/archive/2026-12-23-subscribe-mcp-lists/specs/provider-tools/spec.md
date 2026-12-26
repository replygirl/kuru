## ADDED Requirements

### Requirement: Listen for stateless MCP list changes

Kuru SHALL use subscriptions/listen for advertised stateless list changes on stdio and Streamable HTTP. A signal MUST match the subscription ID and a requested, acknowledged filter. Subscription traffic MUST NOT grant authority, expose client context, renew a tool's progress or trigger replay. Shutdown SHALL cancel the subscription on its own transport.

#### Scenario: Acknowledgment and delivery

- **WHEN** a server accepts a subset of requested tool, prompt and resource list changes
- **THEN** only matching acknowledged notifications mark that alias for refresh, including during calls, and no individual resource subscription is requested

#### Scenario: Shared stdio

- **WHEN** notifications and an active operation share a stdio pipe
- **THEN** the worker keeps request identities distinct, services the active request and sends cancellation for the still-live subscription when the worker closes

#### Scenario: Independent HTTP stream

- **WHEN** the active alias uses stateless HTTP
- **THEN** the client listens with a dedicated POST and ends that response on shutdown or replacement
- **AND** a lost stream can reconnect with pacing and a fresh ID without a GET, a reused cursor or another tool dispatch
