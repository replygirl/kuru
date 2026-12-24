## ADDED Requirements

### Requirement: Explicit personal maintenance

The command line SHALL let the person inspect, export, forget and back up their own personal records without loading workspace configuration, activating an account or starting a conversation. Each command SHALL name the selected scope and state what it excludes. The personal selector MUST refuse project-only operations, missing stores and ambiguous scope combinations.

#### Scenario: Personal inspection in an unavailable project

- **WHEN** the person selects personal status, recent history, bounded notes or export from a directory with unusable configuration
- **THEN** the command uses only the checked personal store and reports its scope separately from structured output
- **AND** no project or account state is created

#### Scenario: Forget selects a single current record

- **WHEN** the person selects a mode, exact owner or named store and active sequence
- **THEN** only that personal row leaves the active snapshot
- **AND** earlier revisions and same-named rows in other scopes survive

#### Scenario: Personal selector cannot expand project authority

- **WHEN** the command also selects a separate worktree store or requests a project-only operation
- **THEN** it fails before any storage or project activation

### Requirement: Independent backup and recovery

A personal backup SHALL preserve the complete native dataset and recorded SQL origin. Verification and restoration SHALL check the same personal marker, history and source scope. Restore MUST require an absent target and a fresh live instance. No project remap may convert either kind of image to the other.

#### Scenario: Restore after explicit removal

- **WHEN** the person verifies and restores a matching personal image after purge
- **THEN** the prior records and revisions reopen under the retained identity with fresh owner authority

#### Scenario: A different personal marker or a project is selected

- **WHEN** the backup's personal identity differs from the active marker, or a personal and project scope are mixed
- **THEN** the operation refuses publication even if project remapping is requested

### Requirement: Independently confirmed removal

Project purge SHALL leave personal memory and its identity in place and report how to remove personal records. A separately confirmed personal purge SHALL remove the selected store's managed trees under the existing maintenance and recovery controls while retaining the identity marker, backups, exports and every project.

#### Scenario: A client still has the personal store open

- **WHEN** an active owner cannot retire or a retained directory has changed
- **THEN** purge fails before deleting a live or substituted store

#### Scenario: Scope-specific removal

- **WHEN** the person confirms the personal purge after restoring a backup
- **THEN** only the matched personal store trees are removed and its marker remains available
- **AND** a project purge in the same data directory leaves the personal store untouched
