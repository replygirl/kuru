# rust-host Specification

## Purpose

Rust applications can run a Kuru session in process while preserving workspace review, permission decisions, runtime budgets and storage ownership.

## Requirements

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

### Requirement: Review supplemental instructions privately

The Rust host SHALL be able to opt into private, one-use review of a complete supplemental instruction manifest. Opening a workspace or enabling tool review MUST NOT grant this authority. Responses MUST reach only the live evaluator for the offered request. They MUST NOT create a durable grant or bypass replanning.

#### Scenario: Nested instructions or a project skill

- **WHEN** a host opted into instruction review and an actor requests a new nested instruction source or project skill that needs review
- **THEN** the host receives its full safe manifest, request ID and turn ID in a private offer
- **AND** it can consent once or reject the offer
- **AND** a newly instructed mutation returns for replanning before any write

#### Scenario: Missing or stale approval

- **WHEN** a complete offer cannot be made, the host declined review or a reply belongs to a different or closed question
- **THEN** the reply grants no new authority and no private review data enters public events

### Requirement: Report startup scope changes

The Rust host SHALL report unverified worktree identity before opening independent memory and explain unavailable external agents after resolving configuration. The embedding guide MUST explain initial account setup and destination confirmation for its data directory.

#### Scenario: Unexpected scope or availability

- **WHEN** the workspace cannot be verified as a linked checkout or an external agent cannot be activated
- **THEN** SDK launch reports the same safe diagnostic for that condition as local CLI startup

### Requirement: Pin a local user on the Rust builder

A Rust host SHALL be able to select a local user, including default, before preparing a launch. Validation and selection MUST follow the same precedence as the CLI. The data directory supplied by the host is the base for the chosen user.

#### Scenario: Pin the original store

- **WHEN** a host pins default while another user is remembered
- **THEN** it opens the original settings and data without changing the selection for other launches

#### Scenario: Invalid selection

- **WHEN** a Rust host provides an invalid user name
- **THEN** preparation fails before configured activity or opening a store

### Requirement: Early Linux shell dispatch

A Rust host SHALL be able to dispatch the reserved child invocations from the executable before starting threads or user interaction. A host without early Linux dispatch MUST refuse restrictive Linux shell operations before re-entering its normal application. Existing memory-only dispatch and unrestricted commands SHALL continue to work.

#### Scenario: Prepared embedding
- **WHEN** a host invokes the early dispatch function before constructing the async runtime
- **THEN** internal child operations return their own process status and ordinary startup continues only for a regular invocation.

#### Scenario: Existing async host
- **WHEN** the host dispatches memory alone and an approved command requests a restrictive Linux profile
- **THEN** the request fails before child creation and explains why the launch is unavailable.
