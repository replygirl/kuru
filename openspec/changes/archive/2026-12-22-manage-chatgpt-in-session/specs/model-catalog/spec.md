# Spec Delta

## ADDED Requirements

### Requirement: Refresh the terminal picker on subscription login

After successful terminal login Kuru SHALL show the available subscription models and refresh the active subscription picker with the provider's exact model and effort choices. Catalog failure MUST preserve sign-in and offer retry guidance. A different active inference route MUST retain its own selection.

#### Scenario: Unknown new choice
- **WHEN** a freshly authenticated catalog advertises an unfamiliar model and effort without curated facts
- **THEN** the person can pick them in the same terminal.

#### Scenario: Unavailable catalog
- **WHEN** the provider cannot return a usable listing
- **THEN** the person can still inspect the successful grant and sees a safe way to retry.
