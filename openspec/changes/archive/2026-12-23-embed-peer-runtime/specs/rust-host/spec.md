## ADDED Requirements

### Requirement: Launch an in-process peer pool

The documented Rust SDK SHALL launch the owned peer runtime using checked project configuration, native provider selection, ordinary session admission and the host's own bundled memory entry points. The SDK MUST retain the reviewed workspace boundary and reject unapproved authority before activation.

#### Scenario: Review before configured activity

- **WHEN** a host prepares a workspace with previously unapproved claims
- **THEN** it can inspect and decline those claims before configured memory, tools or provider activity
- **AND** a one-time review cannot authorize a later changed workspace

#### Scenario: No external engine or terminal

- **WHEN** a sample Rust host dispatches its internal memory invocations and opens a fixture conversation
- **THEN** it runs a peer turn in process with the embedded engine and no separately installed command

### Requirement: Retain runtime authority and public observations

The SDK SHALL submit user text, observe bounded public events and terminal outcomes, return decisions to the original permission evaluator, cancel identified work and await orderly shutdown. It MUST NOT expose actor histories, raw state writes, speaker substitution or a way to grant a denied tool.

#### Scenario: Review only offered actions

- **WHEN** an authorized host receives a tool approval request
- **THEN** it can answer the live request once and cannot authorize a denied or stale action

#### Scenario: Cancel and shut down

- **WHEN** a host cancels a live turn and then awaits shutdown
- **THEN** admitted work settles and the same session can be reopened with its history intact

### Requirement: Document the compatible embedding boundary

The documented public SDK SHALL follow semantic versioning. Breaking changes MUST appear in release notes. Undocumented internals carry no compatibility promise.

#### Scenario: Build the example

- **WHEN** a developer follows the embedding guide
- **THEN** they can identify the supported surface and the required bootstrap and shutdown order
