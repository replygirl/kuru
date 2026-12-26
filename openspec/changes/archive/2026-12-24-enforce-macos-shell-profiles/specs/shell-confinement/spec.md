## ADDED Requirements

### Requirement: Enforce macOS file boundaries

A restrictive macOS shell SHALL use an operating-system profile covering the shell and its descendants. Read-only SHALL refuse filesystem writes. Workspace-write SHALL constrain changes to the tool root, an owner-private scratch directory and declared extra write roots. Both SHALL withhold private state and protected file content even within a writable root.

#### Scenario: Write inside and outside the declared set
- **WHEN** a foreground or background command or a grandchild attempts writes
- **THEN** read-only denies persistence, workspace-write permits ordinary files under the checked workspace, per-command scratch and configured directories, and both reject unlisted locations
- **AND** unrestricted launches retain the caller's ordinary authority.

#### Scenario: Private paths overlap a grant
- **WHEN** private data or a protected file-tool name lies under a declared directory
- **THEN** the restrictive shell cannot read or change a sign-in file or service identity, including through symlinks
- **AND** instruction and build control files remain readable and write-protected
- **AND** a directory grant cannot override a protected descendant or expose an exclusion by moving its parent.

#### Scenario: Previously public hard links
- **WHEN** an existing file also has an independently writable public name
- **THEN** documentation warns that the named policy cannot retract content already shared this way
- **AND** protected Kuru secrets require single-link admission and the confined process cannot create a link to a protected object.

### Requirement: Enforce macOS network and lifetime boundaries

Kuru SHALL deny external shell networking in both restrictive profiles until enabled. Enabling network SHALL continue to deny direct access to Kuru's local sockets and loopback database. All restricted launches SHALL stay under the existing native owner through process-group cleanup.

#### Scenario: Network off and on
- **WHEN** a restricted operation contacts a local socket or a loopback listener
- **THEN** neither accepts the connection, including when outbound network is enabled
- **AND** without network permission the process cannot communicate with a non-loopback listener either.

#### Scenario: Timeout and cancellation
- **WHEN** the command times out, the caller cancels or the session stops a background job
- **THEN** the owner retains the existing cleanup guarantees and no descendant can opt out of that owner or its permissions.

### Requirement: Tell setup refusal from possible command effects

A restrictive launch SHALL require native setup evidence before reporting a running job or applied scope. Failure to establish enforcement SHALL withhold the command. Any offer to retry after a running command shows signs of confinement refusal SHALL warn of possible prior effects and require a fresh, scoped human answer.

#### Scenario: Native setup failed
- **WHEN** a required root, private exclusion or macOS policy cannot be applied
- **THEN** the launcher returns a fixed reason without delivering the operation to an unconfined command interpreter
- **AND** no live job is announced.

#### Scenario: Denial after a partial write
- **WHEN** an attended command has written an ordinary file and ends with a permission error
- **THEN** the review warns that an unrestricted retry can repeat effects and shows its exact checked arguments
- **AND** only an explicit one-use approval can retry them, with no second hook rewrite and no stored exception.

#### Scenario: Ordinary failure
- **WHEN** an approved restricted command exits unsuccessfully without evidence of a permission error
- **THEN** its profile and exit result reach the caller with no automatic replay or extra approval prompt.

#### Scenario: Cancellation during retry review
- **WHEN** cancellation and an affirmative reply reach a pending retry review together
- **THEN** the original bounded, filtered result settles once and the operation reports cancellation
- **AND** no further process starts.
