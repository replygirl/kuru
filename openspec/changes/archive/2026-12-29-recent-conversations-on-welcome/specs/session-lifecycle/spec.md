# Spec Delta

## ADDED Requirements

### Requirement: Recent conversations on welcome
The interactive welcome SHALL offer a bounded newest-first selection of other active conversations from the current workspace. It SHALL show a public prompt preview, the saved mode and available admission time without blocking the first frame. Selecting a displayed row MUST use normal checked session resume.

#### Scenario: Recognize and resume
- **WHEN** the welcome screen has room and eligible saved conversations
- **THEN** each visible row identifies the conversation and clicking it targets that session without sending the draft or copying an old prompt into the composer

#### Scenario: Limit automatic history exposure
- **WHEN** the current session, removed sessions, other workspaces, private messages or an unavailable lookup would otherwise contribute content
- **THEN** the welcome omits them and ordinary typing and session picker access remain available

#### Scenario: A displayed entry becomes unavailable
- **WHEN** a displayed conversation is removed or claimed before a click
- **THEN** the existing selection checks prevent a silent switch or fallback to a different session
