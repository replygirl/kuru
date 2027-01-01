# Spec Delta

## ADDED Requirements

### Requirement: Control interactive review from the originating terminal

A fresh local interactive project SHALL start in Auto with its own provider selected.
The user MUST be able to switch to Explicit or Auto without restarting, inspect and revoke grants, choose a reviewer, set private guidance and inspect recent review outcomes.
The application MUST keep private settings outside actor prompts and project control.
Only the current session can opt in to review of ordinary unrestricted shell commands.
A failed settings read cannot activate automatic review.

#### Scenario: Switch during work
- **WHEN** the user switches to Explicit with a review pending
- **THEN** the pending verdict cannot authorize an effect and existing prompts and rules retain their normal behavior

#### Scenario: Guidance and destination
- **WHEN** the user chooses Jev or edits guidance in the permission controls
- **THEN** the project uses the selected reviewer on eligible turns, never writes the guidance into the conversation and asks the user if the selected reviewer is unavailable

#### Scenario: Reopen a project
- **WHEN** a project reopens after a saved change
- **THEN** the private mode, reviewer and guidance return but ordinary unrestricted shell review requires a new opt-in and prior review history stays outside the reopened conversation

#### Scenario: Unsupported origin
- **WHEN** a guest, remote driver, unattended command or other ineligible request would need approval
- **THEN** the terminal's automatic permission reviewer cannot authorize it

#### Scenario: Review history
- **WHEN** the user inspects recent decisions
- **THEN** the terminal shows outcomes, reason, reviewer, timing, pass count and available usage without exposing arguments, prompts or credentials
