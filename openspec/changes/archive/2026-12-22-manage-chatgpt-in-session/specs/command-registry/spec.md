# Spec Delta

## ADDED Requirements

### Requirement: Native account commands share help and busy policy

The registry SHALL supply working `/auth`, `/login [--device|--no-browser]` and `/logout` commands with generated help and completion. Status MUST show the same local fields as `kuru auth`, immediately even during work. Login and logout MUST refuse during work, explaining why and preserving the draft.

#### Scenario: Busy status
- **WHEN** the provider is holding a turn and the person requests status, login or logout
- **THEN** status responds without a provider request, login and logout neither queue nor run, and no credential value appears.

#### Scenario: Invalid syntax
- **WHEN** an account command has conflicting options or unexpected arguments
- **THEN** usage appears and the command never becomes a prompt or an authentication operation.

#### Scenario: Local and remote sign-out
- **WHEN** the person submits logout while idle
- **THEN** the terminal stays open, awaits the native logout operation without a confirmation, reports the actual local and remote outcomes, and explains shared sign-out and unaffected environment API keys.
