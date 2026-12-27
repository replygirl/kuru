# worker-delegation Specification

## Purpose

Keep delegated tasks private, permission-checked and bounded by their originating turn while preserving a pool of equal parts.

## Requirements

### Requirement: Explicit and private admission

The runtime MUST require an offered delegation tool, an eligible mode, a bounded brief and the same foreground permission service used for native tools. A worker SHALL receive its own brief and applicable workspace instructions, without a part's private context, relationship identity or ability to ask the person a question. Only a bounded attributed result SHALL return to the requester.

#### Scenario: Mode and permission both apply

- **WHEN** a peer-only part proposes delegation, a hook proposes an unavailable destination or a matching denial applies
- **THEN** no worker begins and no provider receives the brief

#### Scenario: Isolated inference

- **WHEN** an eligible part delegates work with authority
- **THEN** a separate record tracks the worker without creating a peer or granting a speaking turn
- **AND** the worker receives no history or notes from the pool and no personal, questioning or external agent authority

### Requirement: Shared capacity and settlement

Worker admission MUST consume an ordinary turn tool slot under the turn's hook allowance. Every worker MUST be subject to finite fan-out and request limits, use the same provider permits as the originating part and stop on turn cancellation. Typed events and headless output SHALL identify exhaustion without including private payloads.

#### Scenario: Single available permit

- **WHEN** the requester has finished proposing tools and only one provider permit is available
- **THEN** delegated work can finish while its requester waits without holding that permit

#### Scenario: No answer within the allowance

- **WHEN** continuations or retries would exceed the worker limit
- **THEN** the worker returns a limited result, the turn records the reason and no further attempt starts

#### Scenario: Turn cancellation

- **WHEN** a worker has started or is waiting for a permit and the turn is cancelled
- **THEN** the pending wait or inference stops, confirmed progress is retained privately and the turn dispatches no further worker calls
