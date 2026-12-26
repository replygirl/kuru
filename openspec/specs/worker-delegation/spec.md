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

### Requirement: Checked workspace work

A worker MUST use a subset of the native workspace tools offered to its initiating part. Each proposal MUST observe the turn's shared tool and hook limits, the worker's request limit and the original permission, path and instruction checks. Interactive asks MUST identify the worker and part without changing the scope of an approval.

#### Scenario: Same file and new file

- **WHEN** the part has a session grant for a file and its worker attempts the same operation
- **THEN** the worker may use that grant for that exact file
- **AND** another target requires its own decision, with a missing review channel returning a permission-required refusal

#### Scenario: Attempt to exceed authority

- **WHEN** a provider invents an unoffered tool or a pre-hook redirects an argument to a denied or protected target
- **THEN** Kuru refuses the call before its effect and grants no new right to the worker
- **AND** the worker cannot ask the person a question, invoke peers, see personal records or contact an external agent

#### Scenario: New instructions

- **WHEN** an admitted path reveals a new nested instruction
- **THEN** the existing workspace review and replanning boundary applies to the worker and invalidates stale proposals

### Requirement: Private tool steps

Worker tool exchanges SHALL stay in that worker's checked private transcript. The runtime MUST stop new work after cancellation or exhaustion, retain ownership of admitted effects through their resolution, and report the limited or refused result without exposing private arguments or receipts in public activity.

#### Scenario: Chain of calls

- **WHEN** an authorized worker uses a tool and needs another provider request
- **THEN** the worker sees its own bounded receipt, the provider request uses the original shared capacity, and the part sees only the bounded returned result
- **AND** admission never expands the part's tool allowance or creates a second hook budget

#### Scenario: A cancelled effect

- **WHEN** the turn stops during a worker tool
- **THEN** the host settles the same owned operation or retains its unconfirmed status, the worker stops and no further proposal runs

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
