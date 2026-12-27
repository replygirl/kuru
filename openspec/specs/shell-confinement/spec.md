# shell-confinement Specification

## Purpose

Define how people select shell authority, how Kuru refuses unenforceable requests and when the original terminal may authorize a single unrestricted operation.

## Requirements

### Requirement: Human-selected shell authority

Kuru SHALL use `unrestricted` as the shell default, with opt-in `read-only` and `workspace-write` profiles. Repository settings require trust review before shell activation. Profile selection SHALL preserve deny rules, managed constraints and the distinction between a permission grant and OS enforcement.

#### Scenario: Existing invocation
- **WHEN** no setting selects a restricted profile
- **THEN** descriptions and approvals identify unrestricted authority, and execution retains the existing environment, output and owner cleanup.

#### Scenario: Layered settings
- **WHEN** configuration selects `shell.profile`, `shell.network` or additional absolute `shell.writable_directories`
- **THEN** the existing layer ordering, provenance and immutable launch overrides apply, including `--shell-profile`
- **AND** changing repository-provided authority invalidates approval of the previously reviewed set.

#### Scenario: Switching an idle session
- **WHEN** a person uses `/shell-profile` with a supported profile name
- **THEN** the selector reports the change for new operations in that session, leaving running jobs unchanged
- **AND** a managed profile lock blocks incompatible changes. A grant from different effective settings cannot authorize the new operation.

### Requirement: Refuse unenforceable shell requests

After hook rewrites and permission evaluation, Kuru SHALL apply the selected shell profile to each foreground, composer and background launch. A platform that cannot enforce it MUST refuse before running the command. Restrictive outcomes SHALL carry a bounded Kuru-authored description of the requested or applied profile, including any uncertainty.

#### Scenario: No enforcing backend
- **WHEN** an allowed command asks for an unavailable restrictive profile
- **THEN** no shell command starts, the refusal states the reason and requested profile, and the result makes no claim that confinement ran.

#### Scenario: Rule denial
- **WHEN** shell is denied or a required approval is absent
- **THEN** the existing permission result takes precedence, with no command or retry offer.

### Requirement: Single attended unrestricted attempt

Kuru SHALL offer only an attached person the option of executing the same checked shell operation once without confinement after a refusal. The decision SHALL name unrestricted authority and distinguish a command that never started from one that may have had effects. A managed profile lock, explicit deny, absent person or stale decision MUST prevent the attempt.

#### Scenario: Unavailable profile before command start
- **WHEN** the person explicitly accepts an unrestricted attempt of the displayed operation
- **THEN** only those immutable post-hook arguments run after rechecking the retained root and permission
- **AND** the result records the exception, the next call keeps its profile, and no remembered grant is created.

#### Scenario: No unrestricted authority
- **WHEN** a sender closes, issues a remembered answer, cannot approve the checked request or cannot display every argument without redaction or clipping
- **THEN** the refusal stands, including for a headless caller with an ordinary shell allow rule.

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

### Requirement: Retain the full private tree during Unix shell launch

A restricted Unix shell SHALL exclude the enclosing Kuru data tree even when the selected local user's private directory is deeper. Launch SHALL preserve the verified path identities across the native handoff. The owner SHALL retain private, configuration and scratch directory reservations through command cleanup.

#### Scenario: Named local profile
- **WHEN** a restricted shell starts inside a workspace containing the shared data tree
- **THEN** it can read an ordinary workspace file but cannot read the original user's files or either named user's files.

#### Scenario: Stale handoff
- **WHEN** a checked data tree, selected leaf or existing prefix changes before the Linux launcher attaches
- **THEN** the launcher refuses the stale handoff before reporting the command ready.

#### Scenario: Cancellation
- **WHEN** an owned worker is cancelled after a restricted launch
- **THEN** it keeps the directory reservations until the process group is retired and removes the command's scratch before announcing cleanup.

### Requirement: Keep the Linux launcher image private to the host

Production Linux shell dispatch SHALL grant execution to system images only. Enabling test support MUST NOT grant an extra executable to an application or SDK host. Only the explicit platform fixture entry may grant its own image for native controls.

#### Scenario: Product built with test support
- **WHEN** a restricted command invokes the host executable outside the allowed system path
- **THEN** the kernel denies execution even if the product was built with test support.

#### Scenario: Isolated native probe
- **WHEN** the process fixture runs its thread or socket controls under the restrictive policy
- **THEN** the fixture executable can start its own probes and observe the enforced restrictions.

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
