# operational-diagnostics Specification

## Purpose
Defines bounded, redacted operational diagnostics for runtime-owning CLI commands.

## Requirements

### Requirement: Bounded project diagnostics

The application SHALL initialize one checked owner-private, fixed-count and fixed-byte JSONL diagnostic ring only for a runtime-owning command after its project writer lease is held and before memory opens. It MUST retain that ring through harness and memory cleanup, finish it before releasing the writer lease, and report bounded setup or write failure without changing an already committed turn result. Read-only and non-runtime commands MUST NOT create the ring.

#### Scenario: Runtime command
- **WHEN** an approved runtime-owning CLI command starts for a canonical project
- **THEN** it records only bounded structured operational fields in that project's existing ring and finishes the ring before writer-lease release.

#### Scenario: Read-only command
- **WHEN** configuration, auth, models, notes, sessions, tools, or selected-note forgetting runs
- **THEN** it creates no diagnostic ring.

### Requirement: Redacted asynchronous turn observations

Runtime and connector code SHALL emit subscriber-neutral asynchronous spans/events for turns, actor work, external tool execution, tool calls settled by pre-dispatch admission, and typed retry decisions.

#### Scenario: Observe work in progress
- **WHEN** the runtime emits turn activity to a subscriber
- **THEN** A turn's tool call that the runtime settles before dispatch — because its name was not offered for that request and phase, or because a pre-tool hook denied it, failed or returned an invalid rewrite — MUST leave one tool record with the `admission` operation, its tool category and its status, and MUST NOT record the tool name or a hook's reason.
- **AND** Records MUST use the existing domain-separated journal digest for turn correlation and MAY contain only stable identifiers, literal operation/status categories, attempt, elapsed time, and already-available byte or token counts. They MUST NOT contain prompts, histories, tool arguments/results, configuration, endpoints, headers, raw caller turn IDs, or error chains.

#### Scenario: Retry and tool result
- **WHEN** a fake provider retries and actor work invokes a successful or failing tool
- **THEN** correlated records contain typed retry and tool status observations without their fake secret inputs or outputs.

#### Scenario: Cancellation
- **WHEN** an asynchronous turn is cancelled
- **THEN** its turn and child observations close without a long-lived entered span guard across awaits.

#### Scenario: Unoffered tool call settled before dispatch
- **WHEN** a speaking actor proposes a tool call whose name was not offered for that request and the runtime settles it without dispatch
- **THEN** the diagnostics ring holds a `kuru.tool` record with the `admission` operation and `error` status, and no record contains the proposed tool name.

### Requirement: Fixed diagnostic presentation

The global `--debug` flag SHALL add only documented operational detail to the
application's fixed target allowlist and SHALL print the resolved checked
project ring directory once on stderr after installation. It MUST NOT enable
`RUST_LOG`, arbitrary third-party logs, raw payloads, or unsolicited stdout/TUI
output. Documentation MUST identify the four 64 KiB `trace-{0..3}.jsonl` files
as a bounded operational ring distinct from the durable semantic turn journal.

#### Scenario: Machine output
- **WHEN** `kuru run --json --debug` starts diagnostics
- **THEN** stdout remains the exact parseable command result and stderr names the existing checked ring directory without exposing a credential.

#### Scenario: Debug and journal distinction
- **WHEN** a user inspects storage documentation
- **THEN** the operational ring is described as fixed-count and bounded while turn journals are described as no-expiry and proportional to turns.

### Requirement: Isolated ring writer

Diagnostic emitters SHALL hand off bounded redacted records without performing synchronous ring I/O on the turn executor. The writer SHALL keep order within the bounded ring, retain checked ownership through its final drain and expose failures at the existing cleanup boundary.

#### Scenario: Shutdown while records are pending

- **WHEN** the runtime has finished emitting observations and the writer still has pending records
- **THEN** cleanup settles accepted records under the ring's storage limits and reports a write failure before releasing the writer lease

### Requirement: Local operation totals

One running harness SHALL count turns, tool calls, provider completion requests, native completion retries and dreams by outcome, summing elapsed milliseconds from a monotonic clock at settlement. The fixed set of counters MUST survive diagnostic rotation, without sampling, writes, external delivery or changes to execution, authority, costs or budgets.

#### Scenario: Mixed outcomes
- **WHEN** turns include permitted and refused tools, provider failures, cancellation, interruption and dreaming
- **THEN** each settled operation contributes once to its category and outcome, including unstarted or uncertain batch receipts, and a completed turn replay adds no work.

#### Scenario: Actual retries
- **WHEN** a native completion is retried
- **THEN** the logical request contributes once and each additional send contributes one retry with its own elapsed time and outcome. A cancelled scheduled delay contributes no retry.

#### Scenario: Independent snapshots
- **WHEN** a person checks totals after the oldest diagnostic file has been overwritten
- **THEN** settled work since this harness started remains counted, no work leaks from another harness and pending work only appears on settlement.

### Requirement: Closed local metrics report

The terminal SHALL show text or versioned JSON via `/metrics [json]`. Runtime commands SHALL support an opt-in `--metrics text|json` report on stderr, including after failure. Both forms MUST state their scope and share a documented, closed vocabulary and numeric units. Snapshots MUST exclude identifiers, payloads, paths, endpoints, secrets and error text. A failed report write MUST leave the command outcome unchanged.

#### Scenario: Private input
- **WHEN** marked inputs, tool arguments, paths, process failures or remote responses contain sensitive text
- **THEN** neither presentation exposes that text, and the JSON conforms to its published schema.

#### Scenario: Existing machine consumers
- **WHEN** a command emits structured output with or without a requested report
- **THEN** its stdout format, diagnostics behavior, structured errors and exit status stay intact, including when the report destination is closed.
