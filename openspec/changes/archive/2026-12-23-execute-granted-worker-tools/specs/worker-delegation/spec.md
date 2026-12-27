## ADDED Requirements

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
