# local-user-profiles Specification

## Purpose
Define how Kuru chooses, identifies and retains one local user and keeps files,
credentials and workspace approvals separate under a shared operating system
account. Existing users keep their original storage paths.

## Requirements

### Requirement: Choose an active local user

Kuru SHALL capture one local user at launch, from a deliberate invocation override, the user's remembered selection, or the existing default in that order. The terminal and a fixed CLI inspection SHALL identify the active user. Repository configuration MUST NOT choose a local user or write a default.

#### Scenario: Upgrade without prior selection

- **WHEN** an installation has existing project or personal data and no selection
- **THEN** launch retains all original directory paths and history without a copy, rewrite or setup step

#### Scenario: Choose once or remember

- **WHEN** the user selects a profile for one launch and independently changes the remembered default
- **THEN** that launch, including workspace changes, retains its selected user
- **AND** subsequent launches without an override use the remembered name

#### Scenario: Refuse ambiguity

- **WHEN** a selection is invalid, an override aliases another user's private root or a remembered selection cannot be verified
- **THEN** the affected invocation refuses to activate ambiguous state
- **AND** an explicit valid selection remains independent of a broken preference

### Requirement: Keep each user's local state independent

Each user SHALL have a distinct storage and personal configuration root. Project and personal memories, sessions, credentials, approvals, workspace trust and saved preferences MUST resolve under the selected user, including during concurrent operation. This choice provides organizational separation within one operating system account.

#### Scenario: Share a checkout

- **WHEN** two users open the same workspace at the same time
- **THEN** each sees its own credentials, approvals, remembered choices and conversations
- **AND** a workspace approval for one cannot grant authority to the other

#### Scenario: Change one history

- **WHEN** a person forks a session, forgets a note or purges one store
- **THEN** the action applies within the selected user only and leaves the other user's history intact

#### Scenario: Save a reviewed document after switching defaults

- **WHEN** a person confirms a selection after a default change
- **THEN** the provided repeat command explicitly retains the reviewed user
- **AND** a different user cannot reuse that confirmation for an otherwise identical result

### Requirement: Preserve user selection in follow-up instructions

When directing a person to perform another account, trust or memory command, Kuru SHALL retain the selected local user in the instruction so that the command cannot silently rely on another remembered user.

#### Scenario: Confirm personal deletion

- **WHEN** the current launch overrides the remembered user and requests an unconfirmed personal purge
- **THEN** the confirmation command identifies that launch's user, including an explicit choice of default

#### Scenario: Keep the supplied storage base

- **WHEN** a purge instruction follows a launch with a custom data directory
- **THEN** it needs the same directory as an argument, without revealing its value or letting a pasted command purge a different base

#### Scenario: Review or sign in

- **WHEN** a selected user needs workspace review or a ChatGPT sign-in
- **THEN** the CLI identifies that user in the follow-up command
