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
