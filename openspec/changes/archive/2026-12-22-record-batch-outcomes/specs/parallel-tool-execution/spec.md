# Spec Delta

## ADDED Requirements

### Requirement: Private batch results survive interruption

An accepted batch SHALL record one bounded result per proposal in the calling part's session, even on failure or interruption. Kuru SHALL preserve completed results and distinguish cancellation, unstarted work and unconfirmed effects. It MUST retain existing authority, cleanup and reconciliation checks, MUST NOT replay uncertain work and MUST NOT copy results into the public transcript, another part or another session.

#### Scenario: A wave is interrupted after one read finishes

- **WHEN** a read completes, its sibling remains blocked, a serial call is queued and the turn stops
- **THEN** the part's subsequent context retains the completed result, a cancellation for the stopped read and an unstarted result for the queued call

#### Scenario: Interruption follows a write

- **WHEN** a file write returns a checkpoint before the next call is interrupted
- **THEN** later context identifies that checkpoint without re-executing the write

#### Scenario: A private checkpoint reply is lost

- **WHEN** the memory owner saves the result but the caller loses the reply
- **THEN** Kuru reconciles the exact write before further mutation and leaves one record without replaying the call

#### Scenario: A process or remote effect has no confirmed result

- **WHEN** a shell command or MCP request is interrupted after dispatch
- **THEN** Kuru awaits owned cleanup, records the outcome as unknown unless cancellation or completion is proven and never automatically resends that call

### Requirement: Stop one running parallel call

The runtime SHALL permit cancellation of one running parallel read without cancelling the turn or its siblings. The continuation MUST contain exactly one result per proposed call in original order with the original IDs. A cancellation request MUST NOT override an actual returned result or make a serial call eligible for parallel execution.

#### Scenario: A single held read is stopped

- **WHEN** a user cancels a single running member while its sibling completes
- **THEN** the member receives an explicit cancellation result, the sibling keeps its actual result and the provider continues with both results in proposal order
