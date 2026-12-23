# Spec Delta

## MODIFIED Requirements

### Requirement: Bounded shutdown dreaming

An eligible exit dream SHALL continue while progressing, without an aggregate deadline. Kuru MUST await actor, hook, tool and memory cleanup after completion, provider failure or cancellation. A silence deadline or lost channel MUST NOT be treated as proof of cleanup. Dream writes SHALL retain existing candidate validation, publication and recovery rules.

#### Scenario: Shutdown dream exceeds its deadline
- **WHEN** a provider stalls until transport silence detection reports failure
- **THEN** the dream ends with the provider failure and Kuru attempts all cleanup, preserving evidence of any unconfirmed settlement.

#### Scenario: Progress continues
- **WHEN** an exit dream keeps making progress beyond 30 seconds
- **THEN** the clock leaves the dream running until it completes, is cancelled or encounters a reported failure.

## ADDED Requirements

### Requirement: Independent exit dream ownership

Normal interactive quit and successful fresh Run SHALL transfer an enabled exit dream to one independently cancellable Kuru worker and return the shell without awaiting inference. Only an admitted worker MAY run it. Kuru MUST restore the terminal, announce the finishing dream and its exact cancel command on stderr, and keep provider work outside the memory service.

#### Scenario: Exact handoff
- **WHEN** a session with completed work quits normally
- **THEN** the worker uses captured project identity, instructions, effective configuration and provider session, holds its own checked memory attachment and exclusive session driver, and takes no terminal, command pipe, extra tool authority or interactive approval.

#### Scenario: Lost ownership
- **WHEN** workspace identity, login, session state or exclusive admission changes before acceptance
- **THEN** the handoff fails closed before dream inference without using a replacement project or driver, reporting success or replaying the completed turn.

#### Scenario: Cancel a finishing dream
- **WHEN** the user runs the announced `kuru cancel-dream ID` command
- **THEN** only that live dream receives cancellation through private local IPC. Completion is acknowledged after cleanup, without signaling a numeric PID. Stale or unrelated identifiers cannot cancel another dream.

#### Scenario: No eligible exit dream
- **WHEN** dreaming is disabled, there is no completed work, the completed answer is reused, or interactive input or rendering fails
- **THEN** foreground cleanup runs without starting an exit dream.
