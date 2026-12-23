# Session lifecycle

## MODIFIED Requirements

### Requirement: Deterministic resume and continue

Exact resume MUST select a nonremoved session in the canonical project and obtain its checked driver before actor, provider or tool work. `--continue` MUST select the most recently updated nonremoved session of the opened workspace by durable catalog order with a stable identity tie-break. A session MAY only run on its checked workspace. Every new invocation MUST start a fresh permission-grant session.

#### Scenario: Continue chooses the durable latest session
- **WHEN** the project contains newer removed sessions and newer sessions from another checkout
- **THEN** continue deterministically selects the most recently updated active session of the opened workspace and never restores a removed session.

#### Scenario: Continue finds no match
- **WHEN** no active session belongs to the opened directory
- **THEN** continue fails clearly and points to the project's other sessions. Earlier rows without a workspace count only for the project's own directory.

#### Scenario: Resume does not inherit authority
- **WHEN** a fresh process resumes, continues or runs a fork whose previous process held session-only tool permission
- **THEN** the transcript and session mode resume after checked claim acceptance but the permission requires fresh admission under the new process.

#### Scenario: Fresh and concurrent sessions
- **WHEN** ordinary new invocations have no explicit selector
- **THEN** each creates a fresh session, distinct sessions may run concurrently and a second driver for the same session is refused.

#### Scenario: Busy explicit selector
- **WHEN** resume or continue selects a session driven by another process
- **THEN** it refuses before private actor context or provider dispatch, preserves the deterministic selected identity in its diagnostic, and does not start a silent replacement session.

## ADDED Requirements

### Requirement: Session workspace labels

The session list and picker SHALL identify the workspace of every displayed session. An unavailable checkout MUST remain visible for inspection, export and fork into the caller's workspace. Missing or substituted workspaces MUST NOT authorize session execution in another directory.

#### Scenario: Checkout disappears or moves
- **WHEN** the repository record and matching checkout move together or the linked directory disappears
- **THEN** the listing shows the checked new location or identifies the missing checkout. A failed selection keeps the original driver and tools.
