# Spec Delta

## ADDED Requirements

### Requirement: Cancellable direct user shell

A direct composer command SHALL execute through the existing shell authority, native launch, finite environment, closed input, bounded capture and recognizable-secret projection. The direct operation MUST skip actor hooks. Cancellation SHALL preserve native ownership through cleanup and surface uncertainty without replay.

#### Scenario: Deny or ask

- **WHEN** policy denies a typed command
- **THEN** no prompt or process appears. An unresolved ask offers the usual once, session, always or deny choices and refusal or cancellation executes nothing.

#### Scenario: One-time decision

- **WHEN** the person allows one typed command once
- **THEN** only that command is authorized. A later actor call has to satisfy its own policy check.

#### Scenario: Captured native execution

- **WHEN** the shell reads stdin, inspects its environment or exits unsuccessfully
- **THEN** stdin is closed, unrelated variables stay absent, Windows uses the built-in stock shell protections and bounded redacted output and exit status return.

#### Scenario: Cancel while running

- **WHEN** cancellation or driver loss wins while the process is active
- **THEN** the owned Unix group or Windows Job is stopped and checked. The invocation retains its lease through cleanup and never signals from a stale numeric identity.
