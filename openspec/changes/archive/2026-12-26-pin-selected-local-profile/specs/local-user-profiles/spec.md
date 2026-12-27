## ADDED Requirements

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
