## ADDED Requirements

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
