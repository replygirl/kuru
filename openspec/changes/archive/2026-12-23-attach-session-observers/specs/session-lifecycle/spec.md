## MODIFIED Requirements

### Requirement: Consistent CLI and TUI session management

CLI session commands and the TUI picker SHALL use the same typed catalog, live-presence and mutation results for list, rename, remove, restore, fork, resume, continue and export. The picker MUST distinguish ordinary and removed sessions, expose settled fork boundaries, distinguish known live presence from unknown presence, and provide actionable driven, changed, pending, missing, removed and uncertain diagnostics without making a provider request. Existing CLI listing array shape MUST remain compatible while safe per-row presence metadata is added. Cancelling the picker's inline rename editor before submission MUST restore the composer input saved when that editor opened.

#### Scenario: Picker and CLI observe the same lifecycle
- **WHEN** a session is renamed, removed, restored or forked through either surface and the other surface reopens the project
- **THEN** both show the same identity, label, status, provenance and transcript and neither lifecycle action invokes a provider.

#### Scenario: Independent ordinary conversations
- **WHEN** two ordinary invocations start from the same project without resume selectors
- **THEN** both are admitted to distinct fresh sessions on one memory owner, each surface identifies its own selection, and a second driver requesting either active session is refused. A client explicitly attached to an existing host may observe its current session without taking a driver claim.

#### Scenario: P30 admission remains absent
- **WHEN** a historical P11 caller without validated session claims attempts another conversation while the project has an active driver
- **THEN** ordinary inspection remains available where its compatible read-only authority permits it, but that caller cannot infer a live-session claim, admit an unclaimed second driver or attach to the active session through a storage connection.
