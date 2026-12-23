# Spec Delta

## MODIFIED Requirements

### Requirement: Bounded typed lifecycle-hook protocol

Kuru SHALL support ordered configured `pre_turn`, `post_turn`, `pre_tool`, `post_tool`, and `speaker_selected` command hooks through one versioned, event-specific, single-request protocol. Each invocation MUST receive only bounded projected event data and stable opaque identifiers on stdin, and MUST return exactly one bounded response permitted for that event. The default MUST detect silence and explicit time budgets MUST remain binding.

#### Scenario: Bounded protocol admission

- **WHEN** Kuru admits and evaluates a hook
- **THEN** hook count, request bytes, stdout, stderr, inactivity or configured duration, aggregate per-turn executions, and aggregate annotation bytes MUST have validated finite limits
- **AND** unknown fields or variants, invalid UTF-8, trailing values, output beyond the bound, and an event-incompatible result MUST fail closed without using partial output
- **AND** effective limits MUST join the reviewed hook authority manifest

#### Scenario: Command progress and explicit limits

- **WHEN** a command exchanges bounded bytes often enough to avoid five seconds of silence
- **THEN** default admission permits it to continue across that interval with no implicit aggregate elapsed-time limit
- **AND** an explicit `timeout_ms` or active `max_total_ms` MUST still stop it at the applicable deadline
- **AND** activity beyond the output bounds MUST NOT prolong a command

#### Scenario: Concurrent active budget

- **WHEN** an operation's aggregate time limit is configured
- **THEN** it SHALL count active hook command wall time, including cleanup and reap
- **AND** overlapping commands SHALL consume their shared active interval once, while provider inference and ordinary tool work SHALL consume none

#### Scenario: Exhausted budgets

- **WHEN** an aggregate count, configured time, or annotation-byte budget runs out
- **THEN** Kuru MUST prevent new pre-event dispatch or record a separate post-event failure without changing settled work

#### Scenario: Malformed pre-hook output

- **WHEN** a pre-tool hook returns a valid object followed by trailing data or an event-incompatible annotation
- **THEN** Kuru rejects the complete response before tool permission evaluation or dispatch and uses no partial rewrite

#### Scenario: Bounded post-hook diagnostic

- **WHEN** a post-turn hook exceeds its stdout limit while stderr contains terminal controls and secret-like text
- **THEN** the settled answer remains unchanged and Kuru records only a bounded escaped hook failure without exposing raw output

### Requirement: Hook process ownership and non-recursion

Every hook process SHALL use Kuru's owned connector launch boundary, with:
- a retained reviewed workspace
- a finite inherited compatibility environment
- bounded pipe draining
- child and tree reaping on success, failure, timeout, cancellation, and caller loss

Lifecycle-hook execution and response handling MUST NOT recursively trigger another lifecycle hook.

#### Scenario: Honest native settlement

- **WHEN** owned hook cleanup starts
- **THEN** Kuru MUST signal before reap and complete cleanup or report it as unconfirmed before the cancelled or completed turn or dream returns, and before tool-host shutdown returns and the project writer lease can be released
- **AND** confirmed progress MUST keep the observer waiting, while stalled cleanup MUST leave the worker holding native ownership and the invocation lease until confirmation

#### Scenario: Post-exit drain

- **WHEN** the root exits
- **THEN** Kuru MUST follow checked reaping and bounded stdout and stderr progress within any remaining invocation deadline
- **AND** a pipe still held through inactivity MUST fail the hook closed without using partial output
- **AND** caller loss during the drain MUST stop it at the next poll

#### Scenario: Nested suppression

- **WHEN** the internal hook-origin marker suppresses configured hooks
- **THEN** Kuru MUST report each suppressed configured hook as a typed `suppressed` outcome at its lifecycle boundary instead of silently skipping it

#### Scenario: Hook launch authority

- **WHEN** Kuru offers hook execution
- **THEN** documentation and diagnostics MUST describe hook commands as process authority and MUST NOT claim an OS sandbox.
- **AND** on Windows, hook launches MUST remove an inherited `PSModulePath` only when the command explicitly selects stock Windows PowerShell. They MUST NOT receive the ToolHost stock-shell module bootstrap.

#### Scenario: Cancellation during a pre hook

- **WHEN** a turn is cancelled after a pre-turn command has started and spawned a descendant process
- **THEN** Kuru terminates and reaps the owned tree, drains bounded output, releases the workspace capability, and performs no provider dispatch before the cancelled operation returns

#### Scenario: Escaped descendant holds stdout

- **WHEN** a hook's root process exits after starting a descendant that leaves the owned process group and keeps stdout open
- **THEN** the hook fails closed on inactivity or its configured deadline and the operation does not wait for the escaped descendant

#### Scenario: Hook starts Kuru internally

- **WHEN** a hook command invokes a Kuru operation that would otherwise cross a configured lifecycle boundary
- **THEN** the originating hook chain does not recursively invoke its own or another lifecycle hook through hook protocol handling, and the nested operation reports its configured hooks as suppressed

#### Scenario: Dream has only real tool events

- **WHEN** a dream participant returns a `dream_suggest` provider call
- **THEN** Kuru may run pre/post tool hooks with its real actor, session, operation, invocation, and call identities and no turn ID, while no user-turn or speaker-selection hook fires

#### Scenario: Cancellation after root exit

- **WHEN** a caller is cancelled after the hook root exits while an escaped descendant still holds its output open
- **THEN** the hook worker stops draining and settles through the owned post-exit cleanup, quiescence reports no unconfirmed cleanup, and Kuru does not wait for the escaped descendant
