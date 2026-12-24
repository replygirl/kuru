# lifecycle-hooks Specification

## Purpose
Define bounded, ordered lifecycle hooks that observe or shape pending work under Kuru's existing trust and permission authority while preserving settled turns, tool effects, and equal-peer speaker selection.

## Requirements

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

### Requirement: Pre-event rewrites receive final validation

`pre_turn` hooks SHALL allow, deny, or rewrite only the pending actor input.

#### Scenario: Validate the final proposed action
- **WHEN** a pre-event hook returns a rewrite or decision
- **THEN** `pre_tool` hooks SHALL allow, deny, or rewrite only the proposed tool arguments:
  - A `pre_tool` rewrite MUST repeat the unchanged proposed tool name.
  - A rewrite that changes the tool name MUST fail closed before any later hook, permission evaluation or dispatch.
- **AND** Hooks for one event MUST run sequentially in effective configuration order, with each valid rewrite becoming the next hook's input.

#### Scenario: Admit a rewritten operation
- **WHEN** Kuru evaluates a final operation after processing hook responses
- **THEN** Before dispatch, Kuru MUST admit a call the runtime dispatches itself only when its exact final name is among the tools offered to that actor for that exact request and phase. This covers every cognitive call, every deliberation call and every dream call, whether hook-rewritten or model-proposed. Every other call MUST pass the ToolHost admission and permission evaluation of its exact final name and arguments. Kuru MUST then apply every ordinary check that applies to the exact final value:
  - input shape
  - budget
  - schema
  - tool-root
  - permission
  - workspace-authority
  - mode-policy
- **AND** A prior grant or evaluation MUST NOT authorize a changed operation.

#### Scenario: Preserve the original and rewritten inputs
- **WHEN** a pre-turn hook changes a user message
- **THEN** Original durable user and raw input MUST NOT be rewritten. The user-facing public transcript, session history and session export MUST keep the original input of a rewritten turn. A full memory export MAY carry the private provenance records and the rewritten input, but never the original.
- **AND** A pre-turn rewrite MUST replace the original in every provider projection of that turn's input:
  - the rewritten turn's own requests
  - every later turn's projection of the public transcript, for every actor, including an actor that did not take part in the rewritten turn
  - resumed sessions and forks that inherit the turn
  - context compaction
- **AND** The provider-facing view MUST be consistent with what the model received, and MUST NOT disclose that a hook rewrote the input. The projection MUST follow the turn's latest attempt: a retried attempt that is rewritten again replaces the retained rewrite, and a retried attempt that sends the original MUST make later projections use the original.

#### Scenario: Retain private provenance
- **WHEN** an actor retains a rewritten input in private history
- **THEN** Wherever the rewritten input is durably retained in an actor's private history, it MUST be accompanied by a hook-provenance record, so hook-authored text is never stored as indistinguishable user speech. Kuru MUST also retain durable turn-scoped rewrite provenance that carries the rewritten input without the original.
- **AND** It MUST retain that provenance, or clear it for an attempt that sends the original, before provider dispatch.
- **AND** Both provenance records MUST remain private: Kuru MUST omit them from every provider projection. Post-hook annotations are separate records and keep their own context eligibility.

#### Scenario: Ordered tool rewrite narrows authority

- **WHEN** two pre-tool hooks rewrite one proposed path in declaration order and the final path is denied by the existing evaluator
- **THEN** neither the original nor rewritten tool operation executes and the denial reflects the exact final operation

#### Scenario: Pre-turn refusal preserves original record

- **WHEN** a pre-turn hook denies an admitted user input
- **THEN** Kuru makes no provider or tool request, preserves the original durable input without replacing it with hook output, and reports the hook refusal truthfully

#### Scenario: Tool name substitution is refused

- **WHEN** a pre-tool hook for a deliberating peer's `remember` call returns a rewrite naming `a2a_send`
- **THEN** Kuru settles the original call as a failed hook outcome, runs no later pre-tool hook, requests no approval, and dispatches neither tool

#### Scenario: Call outside the offered phase tools

- **WHEN** a deliberating peer proposes a tool that deliberation does not offer
- **THEN** Kuru settles that call as refused without permission evaluation or dispatch, even when no pre-tool hook is configured

#### Scenario: Rewritten pre-turn input keeps provenance

- **WHEN** a pre-turn hook rewrites the input and the turn settles
- **THEN** each participating actor's private history retains a `kuru-hook` pre-turn provenance record immediately before the rewritten current input, and the public transcript retains the original input

#### Scenario: Provenance record is never sent to a provider

- **WHEN** a pre-turn hook rewrites the input, the turn settles, a later turn runs and the part's history is compacted
- **THEN** no provider request message carries the `kuru-hook` provenance record, the current request carries the rewritten input, and the private history still holds the record immediately before the rewritten input

#### Scenario: Later projections never carry the original input

- **WHEN** a pre-turn hook rewrites one targeted turn and afterwards a later turn targets a different actor, the part's history is compacted, the session is resumed and a fork of the rewritten turn runs a turn
- **THEN** no provider request message or instructions carry the original input, later public-transcript projections carry the rewritten input in its place, and the user-facing history still shows the original input

#### Scenario: Retry without a rewrite projects the original

- **WHEN** a pre-turn hook rewrites a turn, the attempt stops after the rewrite is retained but before provider dispatch, and the retried attempt's hooks allow the original input unchanged
- **THEN** the retry sends the original input, later public-transcript projections carry the original input, and no provider request carries the earlier rewritten text

### Requirement: Post-event hooks preserve settled work

`post_tool` and `post_turn` hooks SHALL observe only bounded projections of immutable settled results.

#### Scenario: Handle the result of a post-event hook
- **WHEN** a hook runs after the original operation has settled
- **THEN** They MUST NOT rewrite, replace, suppress, relabel, retry, or roll back the result, answer, effect, usage, receipt, or durable record. A post hook MAY return a bounded annotation recorded separately with hook identity and outcome.
- **AND** A post-tool annotation MAY accompany the unchanged result to the receiving actor; a post-turn annotation MAY become eligible only for later actor context. Every annotation MUST pass the receiving actor's existing visibility and context-fit policy, and omission MUST be reported without implicit provider dispatch.

#### Scenario: Post-tool failure after mutation

- **WHEN** a mutating tool settles successfully and its post-tool hook times out
- **THEN** the mutation, result, receipt, usage, and settled observation remain successful while a separate bounded hook failure is recorded

#### Scenario: Annotation exceeds later context

- **WHEN** valid post-event annotations do not fit the receiving actor's context budget
- **THEN** Kuru deterministically omits the eligible annotations, reports the omission, and neither changes the settled work nor starts a new turn

### Requirement: Speaker hooks cannot supervise peer selection

Kuru SHALL invoke `speaker_selected` only after the active mode policy selects and the runtime validates an eligible speaker. The hook MAY observe the immutable selection or stop its dispatch. It MUST NOT substitute an actor, alter eligibility or reason, request reselection, grant tool authority, or replace the mode policy. A stop MUST produce no provider dispatch for that selection and MUST preserve equal-peer topology.

#### Scenario: Attempted speaker substitution

- **WHEN** a speaker hook returns an actor different from the validated mode-policy selection
- **THEN** Kuru rejects the hook result and dispatches neither the selected nor proposed replacement actor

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

### Requirement: Tool hooks match the immutable proposed tool

Before launching a pre-tool or post-tool command Kuru SHALL match its optional
`matcher` against the tool's identity. A pattern without an alias matches
non-MCP tool names, including cognitive and dream calls. An alias selects only
tools from that exact configured MCP server, matching the original name from
the offered catalog. The case-sensitive whole-name glob supports `*` for
zero or more characters and `?` for one. Omitting the matcher SHALL select
every call reaching that event.

#### Scenario: Only selected hooks participate

- **WHEN** Kuru evaluates the configured hooks for a proposed tool
- **THEN** an unmatched hook MUST spend no process, execution or annotation budget and leave no hook observation.
- **AND** selected hooks retain their configured indexes, order, suppression and decision rules.

#### Scenario: Hook payload and argument rewrites

- **WHEN** Kuru invokes a tool hook
- **THEN** for MCP calls the version 1 request MUST carry the MCP permission selector in a top-level `mcp` field independent of the existing payload.
- **AND** argument rewrites MUST preserve the exact proposed name and cannot change hook selection, the MCP identity, or the final permission checks.

#### Scenario: First matching command is second in the list

- **WHEN** a read runs under a one-invocation budget with a write-only hook first and a read hook second
- **THEN** only the read hook starts and Kuru records its original index

#### Scenario: Two MCP servers advertise the same tool

- **WHEN** a pre-tool matcher denies a glob on one alias and an allowed call to the same original name targets another alias
- **THEN** only the first call is denied, and the hook sees its resolved alias and original tool alongside the unchanged payload name

#### Scenario: Parallel post hooks keep their own selection

- **WHEN** two parallel reads settle and only one matches a post-tool entry
- **THEN** only the selected result reaches that command, and both calls retain their receipts and order

#### Scenario: Existing and suppressed hooks

- **WHEN** a chain contains an unfiltered hook and a matcher for an unrelated tool below an owned hook launch
- **THEN** only the unfiltered hook is reported as suppressed and no command launches
