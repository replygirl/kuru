# Spec Delta

## ADDED Requirements

### Requirement: Sign in without leaving a conversation

A signed-out subscription terminal SHALL open with login guidance and keep refused prompts editable. Browser, manual browser and device sign-in SHALL show usable guidance in transient UI. Escape MUST cancel a pending authorization and release callback resources. Authentication material, identifiers, URLs and codes MUST stay out of conversation history, part memory, exports and diagnostics.

#### Scenario: Draft and local controls
- **WHEN** a person submits text while signed out
- **THEN** no turn starts, local controls stay usable, and after sign-in the person can send that draft in the same process and session.

#### Scenario: Interrupted or unsuccessful authorization
- **WHEN** authorization is declined, expired, superseded, cancelled, unable to bind or otherwise unsuccessful
- **THEN** the terminal shows fixed recovery guidance, preserves any current grant and returns waiting messages to the draft.

#### Scenario: Failed desktop handoff
- **WHEN** launch of the browser fails or is disabled
- **THEN** the URL stays visible for manual use, and Kuru never owns or terminates the browser.

#### Scenario: Input during login
- **WHEN** messages arrive before login completes
- **THEN** ordinary approved success sends them in order, while a different account or missing permission returns them unsent for an explicit decision.
