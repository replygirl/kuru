# Spec Delta

## ADDED Requirements

### Requirement: Bounded actor recovery

The runtime SHALL detect an ended or stalled active part or relationship worker, release its permit and restore the same identity, namespace, provider and session permits before later work. It MUST allow at most three replacements per continuously registered identity in one harness and zero automatic redispatches. On exhaustion the identity SHALL remain active and report why it is unavailable.

#### Scenario: Lost response
- **WHEN** an actor ends during a provider request
- **THEN** the invocation remains unreplayed, its durable history and usage evidence survive, the next request can reach the same identity and unrelated peers receive none of its private history.

#### Scenario: Progress and silence
- **WHEN** a provider stops making progress during streaming or a sizing probe, or an actor reports a typed memory operation deadline
- **THEN** the lost operation releases capacity and triggers recovery while ongoing progress, a wait for a parallel permit, a permission prompt, cancellation and ordinary provider errors consume no replacement count.

#### Scenario: Delayed accounting
- **WHEN** the provider has delivered an event and its observer is recording usage
- **THEN** provider silence starts again when the observer returns, and an accounting failure keeps its own typed cause.

#### Scenario: Repeated loss
- **WHEN** the third replacement of the same worker is lost
- **THEN** further requests report its unavailability and reason, other identities can still answer and membership and role coverage remain intact.

#### Scenario: Recovery barriers
- **WHEN** an actor has ended before or during an aborted turn drain, owner loss cleanup or shutdown
- **THEN** observed task termination satisfies its barrier and cleanup still awaits the remaining workers and checks memory outcomes.

### Requirement: Sustained per-session parallelism

Each session SHALL retain its own configured `max_parallel` bound on actor provider calls across turns and consultations. Interruptions and failures MUST release permits before later work can consume them.

#### Scenario: Concurrent sessions under load
- **WHEN** sessions on one project repeatedly mix successful turns, failures, cancellation and consultation with enough runnable peers
- **THEN** each independently reaches its configured bound, never exceeds it and can saturate again after interruptions.
