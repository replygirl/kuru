# parallel-tool-execution Specification

## Purpose
Define how Kuru admits independent native reads in provider order, executes them concurrently within runtime and retained-handle bounds, preserves each call's checked authority and identity, drains cancellation safely, and returns deterministic protocol results while reporting truthful completion activity.

## Requirements

### Requirement: Ordered admission and bounded independent execution

For a provider completion with several tool calls, the runtime SHALL admit each call in provider order against the remaining turn budget and the connector's actual effect classification.

#### Scenario: Select calls for a parallel wave
- **WHEN** an actor proposes more than one tool call
- **THEN** It SHALL execute contiguous already-authorized independent native reads in bounded concurrent waves, including `file_read`, `file_list`, `grep`, `glob` and `web_fetch` when their exact per-call authority can be held through execution. A fresh foreground or request-bound Once approval SHALL dispatch its call immediately through the serial path.
- **AND** Mutating, cognitive, A2A, skill-activation, shell, MCP and unclassified calls MUST be serial barriers unless a later separately specified contract proves independence. No model-provided name, argument or annotation may declare its own call independent.

#### Scenario: Native read wave overlaps under a bound

- **WHEN** a completion contains two already-authorized independent native reads and the configured concurrency limit permits two
- **THEN** both enter checked execution before either settles, peak active calls remain within the limit, and neither waits for the other's result

#### Scenario: Fresh approval and mutation remain serial

- **WHEN** an eligible read requires a fresh Once answer or a wave is followed by a file mutation, shell, MCP, cognitive or unknown call
- **THEN** the Once call dispatches under its original request-bound approval before later admission, and the serial call starts only after every earlier wave call has settled or drained

### Requirement: Per-call authority, cancellation and receipts

Each call SHALL retain its validated arguments, provider call ID, admitted turn/invocation identity, own permission result, cancellation fence, and result receipt.

#### Scenario: Execute a member of a wave
- **WHEN** the runtime prepares or settles an individual parallel tool call
- **THEN** Search admission MUST discover bounded checked candidates, decide each candidate's exact permission, and review only allowed candidates' nested instruction ancestry before any path or content is exposed.
- **AND** Parallel checked execution MUST revalidate the root, checked target or candidate facts, current permission authority and instruction generation before an effect or result; a changed fact SHALL refuse or require replan rather than reuse stale authority. `web_fetch` SHALL retain its existing per-connection and per-redirect destination validation.
- **AND** A denial or required headless review MUST dispatch zero effects for that call. Cancellation SHALL stop admission, cancel and drain owned wave work before return, emit one settled observation per admitted call, and MUST NOT replay an ambiguous effect.

#### Scenario: Search review precedes overlap

- **WHEN** `grep` and `glob` have checked allowed and denied candidates without a fresh foreground decision or instruction activation
- **THEN** their bounded candidate admission is serial, denied paths never enter result or instruction review, and the allowed checked search executions can overlap other admitted reads

#### Scenario: Authority changes after admission

- **WHEN** an admitted path's checked permission facts, workspace, permission grant or nested instruction generation changes before checked execution
- **THEN** that call returns a bounded refusal or replan result without reading the changed target or publishing unreviewed instruction bytes

#### Scenario: Cancellation during an active wave

- **WHEN** a controlled turn is cancelled with native reads or a bounded fetch active
- **THEN** the runtime drains the owned calls, settles each admitted call once with its actual outcome, and performs no later serial mutation or provider continuation

### Requirement: Deterministic continuation and truthful activity

The runtime SHALL preserve the provider's call IDs, item/call distinction, per-call budget accounting and original call order in the protocol-complete result continuation, even when execution and projected progress settle out of order.

#### Scenario: Report a parallel wave
- **WHEN** the runtime observes or hands back results from a group of calls
- **THEN** An instruction publication SHALL create a replan boundary for later calls rather than allowing them to run under stale prompt authority. Start and settlement events SHALL describe the actual active calls, and the TUI SHALL remove each settled call from its activity set without removing another still-running call.

#### Scenario: Out-of-order settlement, ordered continuation

- **WHEN** the second admitted read settles before the first
- **THEN** projected activity reflects the second settlement immediately, while the provider receives one bounded result for every call in original order with unchanged call IDs

#### Scenario: Instruction activation stops later dispatch

- **WHEN** a read activates newly reviewed path-specific instructions during ordered admission
- **THEN** no later call in that completion executes under the previous instruction state and its result explains the required replan

### Requirement: Lifecycle hooks preserve parallel-call ordering

P14 SHALL run each call's pre-tool chain inside P06's original-order admission before that call can dispatch.

#### Scenario: Apply hooks to a wave
- **WHEN** parallel tool proposals encounter lifecycle hooks
- **THEN** Independent calls MAY retain P06 concurrency after their own admission. Each call's post-tool chain SHALL begin only after that call has one immutable settlement and MAY complete independently, but provider continuation MUST retain original call order, unchanged call IDs, exact settled results, and per-call ordered annotations.
- **AND** A hook failure or rewrite that creates a replan boundary MUST stop later dispatch according to the existing ordered-admission contract rather than allowing later calls to execute under stale authority.

#### Scenario: Reverse settlement with annotations

- **WHEN** two admitted independent reads settle and finish their post-hook chains in reverse order
- **THEN** activity may reflect actual settlement timing while provider continuation contains both unchanged results and their annotations in original call order

#### Scenario: Earlier rewrite activates new authority

- **WHEN** an earlier pre-tool rewrite changes instruction or permission authority relevant to a later proposed call
- **THEN** the later call does not dispatch under its stale proposal and the existing replan semantics remain authoritative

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

### Requirement: Share context across proposed calls

The runtime SHALL size results of a batch against the resolved request budget, accounting for required input and output reserve. Each call MUST have a deterministic allowance independent of completion order and a bounded result under its own identity. The ordinary context preflight SHALL still decide whether mandatory input fits.

#### Scenario: Several oversized results share a small window

- **WHEN** the part requests several large results and the next request has room for required fields and bounded receipts
- **THEN** all calls have valid results on that continuation without dropping calls, rerunning a tool or spending the output reserve

### Requirement: Owned serial filesystem work

Serial native file tools SHALL perform checked filesystem work off the async executor. Each operation MUST retain its root, exclusions, exact permission decision and checkpoint identity. Cancellation and cleanup MUST wait for accepted mutations to settle before reporting a turn outcome or releasing their authority. Scheduling MUST preserve the existing serial barriers and introduce no work deadline.

#### Scenario: Unrelated work while a file change is held

- **WHEN** an authorized write reaches a fixture gate on its worker
- **THEN** another part's request and a terminal frame complete before the gate opens, while the next serial mutation remains pending

#### Scenario: Cancellation after dispatch

- **WHEN** the user cancels during an issued file mutation
- **THEN** settlement precedes the turn outcome, committed bytes agree with the matching checkpoint, and no file change runs detached afterwards

#### Scenario: Cancellation before authorization

- **WHEN** a pending file request loses its turn before permission is granted
- **THEN** no mutation starts and no checkpoint claims a change
