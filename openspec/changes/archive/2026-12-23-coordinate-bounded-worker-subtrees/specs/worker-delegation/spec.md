## ADDED Requirements

### Requirement: Work within an admitted subtree

A worker MUST use the originating part's checked offer, grants and remaining turn capacity when delegating. The runtime SHALL count the first worker at depth one, cap depth at three and cap direct workers at four per requester. A lower mode limit MUST take precedence. A child SHALL receive only its own brief and applicable instructions, with its bounded result returned to its immediate requester.

#### Scenario: Parent and child

- **WHEN** a worker delegates a permitted check
- **THEN** the child start spends one more turn tool slot, and its tools share that allowance and the existing hook allowance
- **AND** a distinct private transcript identifies both the immediate worker and originating part
- **AND** the child has no new authority to ask the person questions or access personal or part history

#### Scenario: Beyond a declared limit

- **WHEN** the next handoff exceeds the allowed depth, direct fan-out, handoff share or turn capacity
- **THEN** no child request starts, and the worker result, activity and headless turn identify the applicable limit

### Requirement: Deterministic sibling work

The runtime SHALL allow independent sibling inference within the turn's provider capacity. It MUST release a requester's permit before waiting for a child and preserve proposal order for tool effects, budget decisions and returned results. Cancellation MUST reach all waits and retain ownership until work has settled or carries an explicit uncertain result.

#### Scenario: Opposite completion orders

- **WHEN** sibling requests with fixed replies finish in opposite orders
- **THEN** the same effects execute and both runs report the same result order, tool allowance and limit reasons
- **AND** the usage ledger counts each provider attempt once under its originating part

#### Scenario: Shared permit

- **WHEN** the only available permit was used for an answer requesting delegation
- **THEN** its child can acquire that permit, return its result and let the requester continue

#### Scenario: One sibling in a provider and another in a command

- **WHEN** the person cancels the turn while a command and provider request are both active
- **THEN** both settle, no further tools or requests begin and no child process survives
- **AND** a lost outcome stays uncertain through its parent handoffs
