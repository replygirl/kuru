## MODIFIED Requirements

### Requirement: Owned shell jobs across turns

Kuru SHALL expose distinct `shell_start`, `shell_poll` and `shell_kill` operations under normal tool permissions, hooks, budgets and receipts. Each start MUST satisfy shell authority for the effective command and retain the owning session barrier and native process tree. A successful start SHALL return an opaque session handle without awaiting exit. Turn completion and elapsed time MUST NOT stop an admitted job started by a part.

#### Scenario: Start requested or rewritten

- **WHEN** a part proposes a background start, including one changed by a hook
- **THEN** the usual shell gate and any stricter operation rule apply before launch, an explicit denial wins and unattended callers cannot grant themselves authority
- **AND** the same checked workspace and effective process policy apply as for a foreground command

#### Scenario: Slow command and repeated poll

- **WHEN** a command outlives its turn and writes across several reads
- **THEN** each authorized reader can obtain status and further bounded redacted output, with omissions visible, no duplicated previously delivered bytes and no unresolved secret suffix
- **AND** completed status includes the exit outcome and replaying a settled turn performs no further launch

#### Scenario: Stop and session release

- **WHEN** the person or an authorized part stops a job, the owner is lost, the session changes or the host shuts down
- **THEN** the appropriate native owners cancel and reap their complete trees using retained authority
- **AND** stalled cleanup is reported and retains ownership, capacity and the session barrier until confirmed

#### Scenario: Exhausted admission or stale handle

- **WHEN** a start would exceed the bounded live and retained capacity or a later operation supplies a missing, evicted or different session's handle
- **THEN** Kuru refuses without starting or controlling a process or revealing output from another job

#### Scenario: Temporary worker owns a command

- **WHEN** a worker starts a command in an authorized session
- **THEN** the same admission limits and retained native ownership cover the command, and only that worker can exercise its handle
- **AND** the worker closes its owned commands when it finishes, fails or is cancelled, without affecting the part's jobs
- **AND** unresolved cleanup retains the native owner and session barrier until verified
