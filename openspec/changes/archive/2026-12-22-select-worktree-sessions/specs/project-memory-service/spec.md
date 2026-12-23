# Project memory service

## ADDED Requirements

### Requirement: One launch and administration scope

The runtime, diagnostic project identity, project leases, maintenance, backup, import, restore and ordinary memory commands MUST use the checked shared scope. Commands acting on a particular project MUST identify its directory. An unverified Git link MUST visibly fall back to independent storage before any store write. Tools, instructions, grants and checkpoints MUST keep the actual workspace.

#### Scenario: Worktree maintenance
- **WHEN** a person starts a purge in a linked worktree
- **THEN** the command identifies the shared project, warns that the whole project is affected and requires explicit confirmation before removal.

#### Scenario: Unverified checkout
- **WHEN** a checkout claims a repository which does not identify it
- **THEN** a visible warning precedes storing any session and the repository's memory stays inaccessible.
