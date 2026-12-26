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
