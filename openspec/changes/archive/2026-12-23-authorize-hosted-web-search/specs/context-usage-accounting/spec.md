## ADDED Requirements

### Requirement: Account for a hosted search

Each submitted hosted search SHALL have its own durable invocation admitted before dispatch on the originating session's usage ledger. Kuru MUST bind it to the actor, operation, effective model and actual subscription route, record provider timing and reported usage, and settle success, failure or cancellation through the usual accounting rules. A search MUST count as a normal tool call.

#### Scenario: Verified search and replay

- **WHEN** the provider answers a search and the completed turn is retried
- **THEN** the ledger reflects one additional search invocation and replay sends no further request

#### Scenario: Search fails or is cancelled

- **WHEN** a search fails or is interrupted after admission
- **THEN** observed usage and attempt intervals remain attributable to the same invocation and missing components remain unknown
- **AND** denied calls and failed accounting admission dispatch no search
