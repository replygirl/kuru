# Spec Delta

## ADDED Requirements

### Requirement: User shell evidence in session history

Each completed composer command SHALL append one distinct settled user evidence record to its checked session, preserving recognizable-secret filtering of command and output before storage or projection. It SHALL have a stable occurrence identity, no assistant speaker or pending turn and no impact on turn counts. Subsequent prompts SHALL see the labelled entry through ordinary public visibility and context limits.

#### Scenario: Repeat and resume

- **WHEN** a command is repeated with the same output and the user reopens or forks the session
- **THEN** each occurrence keeps its own identity and session provenance on the public chain. Neither produces an actor tool message, private history, prompt recall entry or new speaker.

#### Scenario: Prompt after evidence

- **WHEN** a person's next prompt follows a command, including the first prompt of a session
- **THEN** public context can show the bounded, labelled user command and result under the mode policy. Neither raw recognizable secrets nor a provider tool-call identity enter context.

#### Scenario: Checked publication

- **WHEN** a stale driver submits evidence, publication is uncertain or an incompatible peer tries to read the new record
- **THEN** checked ownership and compatibility failures prevent mistaken success. A confirmed append advances the public head with the matching user row atomically, and recovery never re-executes the command.
