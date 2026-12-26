## MODIFIED Requirements

### Requirement: Enforce Linux shell authority

On a supported Linux host, the owned launcher SHALL enforce the selected restrictive profile on the interpreter and descendants, including foreground, composer and background operations. Read-only denies file writes. Workspace-write permits ordinary file changes only under the checked root, its private command scratch and explicitly granted directories. Neither profile may expose protected content or Kuru's private services.

#### Scenario: Ordinary writes and protected paths
- **WHEN** a Linux user selects workspace-write on a supported host
- **THEN** the interpreter and a grandchild can create, update, rename and remove ordinary files inside the declared set
- **AND** neither may change protected instruction files, traverse a protected alias, move a private ancestor or read hidden file content.

#### Scenario: Network choice
- **WHEN** a foreground or background operation selects a restrictive profile
- **THEN** local sockets and loopback services stay unavailable even with outbound network enabled
- **AND** network off withholds external connections too.

#### Scenario: Missing kernel guarantee
- **WHEN** the host, policy or changed directory identity prevents required enforcement
- **THEN** no user source runs, the call reports the unsupported request and a running job is never announced.

#### Scenario: Process lifetime
- **WHEN** an approved operation forks or is interrupted by a timeout, cancellation or job stop
- **THEN** descendant authority never exceeds the parent's and cleanup retains ownership through native retirement
- **AND** operations requiring unsafe thread sharing fail inside the profile without a silent unrestricted retry.

#### Scenario: A writable directory contains protected names
- **WHEN** a restricted command tries to move a directory containing a protected name
- **THEN** the protected entry stays in place
- **AND** the command may still move a directory that the launcher verifies has only ordinary contents.

#### Scenario: File creation permissions
- **WHEN** a restricted command changes its file creation mask
- **THEN** a new file or directory is created under the requesting task's mask and the kernel's ordinary ACL rules.

#### Scenario: Descendant progress
- **WHEN** an intermediate process exits or another child waits to connect to a permitted destination
- **THEN** an active shell's other descendants can still perform permitted operations
- **AND** the same access limits remain in force.
