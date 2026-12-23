# Session lifecycle

## ADDED Requirements

### Requirement: Checked cross-workspace resume

An exact CLI or TUI resume in another available worktree SHALL name and use the session's verified workspace. Kuru MUST review that workspace's own configuration, instructions, tools, grants and account destination before dispatch. The target MUST match the current project, store, live generation and selected catalog row. Refusal MUST preserve an existing terminal's active session.

#### Scenario: An invocation crosses checkouts
- **WHEN** a session stored in another checkout is selected by ID or through the picker
- **THEN** the tool root, configuration, commands, instructions, file checkpoints and trust belong to the target. Explicit invocation overrides remain in force. A one-time source approval and source grants confer no target permission.

#### Scenario: Changed or denied destination
- **WHEN** a target disappears, its Git identity or catalog changes, or the target review is refused
- **THEN** no substitute workspace, driver, store or provider may proceed. A running terminal keeps its original claim and authority.

#### Scenario: Successful terminal handoff
- **WHEN** a reviewed target is admitted while the terminal already holds another session
- **THEN** the former session releases its claim after the new admission. New subscriptions use the selected session. Unsent input stays available without becoming a turn.
