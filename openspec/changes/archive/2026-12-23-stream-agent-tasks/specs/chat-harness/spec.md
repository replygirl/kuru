## ADDED Requirements

### Requirement: Public A2A task streams

Root and part endpoints SHALL advertise and serve authenticated A2A 1.0 SendStreamingMessage and SubscribeToTask. Each stream MUST start with the current authorized task and end at settlement with one authoritative result or explicit evidence failure. A public preview MUST remain bounded, provisional and isolated to its own worker. Stream loss MUST leave admitted work addressable without resending.

#### Scenario: A caller reconnects while the task runs

- **WHEN** an authenticated caller disconnects and subscribes through the original endpoint during a turn
- **THEN** the current task precedes any new updates, the provider runs once and the settled journal determines the final result.

#### Scenario: A later caller reuses a message ID

- **WHEN** different conversations reuse one message ID while an earlier stream remains unread
- **THEN** each sees only its own public text and settlement. No reasoning summaries, deliberation, activity or another conversation's tail are exposed.

#### Scenario: Subscription is unavailable

- **WHEN** the caller lacks credentials or requests a foreign, unknown or terminal task
- **THEN** authentication precedes lookup, an inaccessible task returns task not found and a terminal one returns unsupported operation.

#### Scenario: Shutdown while subscribed

- **WHEN** the first signal starts draining and a second can still cancel accepted work
- **THEN** either completion or cancellation closes each attached stream after settlement without waiting for another turn or client disconnect.
