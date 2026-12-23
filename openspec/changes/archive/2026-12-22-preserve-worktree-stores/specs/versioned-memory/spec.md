# Versioned memory

## ADDED Requirements

### Requirement: Earlier worktree stores stay independent

A verified linked workspace with an earlier store at its exact directory SHALL announce that store once during session launch. Sessions MUST keep using shared project memory. A person naming the separate store MUST be able to inspect and export its current records, revisions and session catalog, or confirm its independent purge. Inspection MUST NOT initialize, migrate, repair or merge that store.

#### Scenario: A conversation after linking
- **WHEN** a user starts and continues a session after the directory becomes a verified worktree
- **THEN** Kuru offers a command for the prior store. After the notice is delivered the same launch path does not repeat it. No prior row enters the shared project or changes in the separate store.

#### Scenario: Historical inspection
- **WHEN** the user names a worktree's separate store to read status, history or sessions or to export memory or a conversation
- **THEN** Kuru identifies the directory, validates the existing supported schema, and uses read-only access. It refuses mutation, session admission, missing scope, invalid identity and unrelated paths.

#### Scenario: Independent removal
- **WHEN** the user names the separate store and explicitly confirms its purge
- **THEN** Kuru acquires the corresponding maintenance and native cleanup authority and purges only that scope. The shared project and existing backups survive.
