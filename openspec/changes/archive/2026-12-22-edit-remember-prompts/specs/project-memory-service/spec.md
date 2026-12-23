# Spec Delta

## ADDED Requirements

### Requirement: Project composer submissions

The memory service SHALL store literal composer submissions under the
dispatching session's checked claim. A bounded read SHALL return only
submitted prompt text and source session identities from active sessions
of this project, selected session first, with a truncation signal.
Unsent text, model output, generated command expansions, scripted turns,
private part history and non-prompt commands MUST stay outside this record.

#### Scenario: Concurrent sessions and restart

- **WHEN** two live sessions submit prompts and the application restarts
- **THEN** each session's literal prompts remain recallable, including original custom command text. A different driver cannot append under another session's claim.

#### Scenario: History lifecycle

- **WHEN** the user removes a session or opens another project
- **THEN** fresh recall omits that session or the original project's submissions. Restoring a session makes its entries available again. Project purge removes the history.

#### Scenario: Limited window

- **WHEN** the read reaches a count or byte limit
- **THEN** the response contains only whole entries and signals that part of history is outside the window.
