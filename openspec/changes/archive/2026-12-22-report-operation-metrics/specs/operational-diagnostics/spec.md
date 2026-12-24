# Spec Delta

## ADDED Requirements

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
