# Spec Delta

## ADDED Requirements

### Requirement: Verify Windows shell authority before sending the command

Kuru SHALL run restrictive Windows shells and their descendants with a per-launch OS boundary and the existing owned Job. It SHALL withhold user code until native isolation, standard PowerShell modules and the scoped file channel are ready. No restrictive request may silently fall back to ordinary account authority.

#### Scenario: Ready shell
- **WHEN** a foreground call, composer operation or background job requests a restricted Windows shell
- **THEN** stock Windows PowerShell initializes the shipped Management and Utility modules with explicit inherited handles and a private console
- **AND** the owner rechecks the retained workspace, selected authority and cancellation before releasing the command or reporting a started job.

#### Scenario: Setup fails
- **WHEN** a required Windows capability, path reservation or startup check fails
- **THEN** the source stays with Kuru, the refusal names the unmet condition and no job is published
- **AND** only confirmed setup refusal can lead to the existing attended pre-execution exception.

### Requirement: Check live Windows shell file operations

A restricted Windows shell SHALL have no direct grant to project or personal data. Kuru SHALL check each operation on retained local roots. Read-only MUST deny writes. Workspace-write SHALL allow ordinary files in the workspace, a private temporary directory and declared extra directories. Kuru MUST explain which PowerShell operations can use these roots and how direct access differs.

#### Scenario: Live operations
- **WHEN** a command reads an ordinary project file or writes a permitted name through a supplied PowerShell file command
- **THEN** reads return the checked bytes and permitted writes take effect on the live tree
- **AND** a direct call from the process or a descendant gains no broader file access.

#### Scenario: Exclusions inside grants
- **WHEN** a request targets protected content, an alias, a reparse point, a new protected component or the enclosing Kuru data tree under any root
- **THEN** it cannot disclose or modify private content, even for a named local user
- **AND** instruction files and user configuration remain write-protected.

#### Scenario: Untrusted input
- **WHEN** a process sends a malformed, oversized or unauthorized request on an inherited handle
- **THEN** Kuru refuses that operation within fixed bounds and never interprets request data as code or grants an unchecked handle.

### Requirement: Retain Windows network and cleanup protections

Windows SHALL enforce the separate network selection for the full restricted process tree. Local private services MUST remain unavailable with either selection. Cancellation, timeout and job stop SHALL retain native ownership and directory reservations through settlement.

#### Scenario: External listeners
- **WHEN** networking is off
- **THEN** neither the command nor its descendants can connect to an external host, a loopback listener or an outside local service pipe.

#### Scenario: Outbound permission
- **WHEN** networking is enabled
- **THEN** the command may use the outbound internet capability while local memory services, database listeners and private records remain inaccessible.

#### Scenario: Cleanup
- **WHEN** an active operation times out or stops while a descendant is running
- **THEN** Kuru stops the owned tree and retires the private handles and scratch directory before declaring cleanup complete.
