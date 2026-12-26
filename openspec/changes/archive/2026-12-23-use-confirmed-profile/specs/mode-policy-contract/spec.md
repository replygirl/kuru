## ADDED Requirements

### Requirement: Confirmed preferences for IFS peers

The IFS declaration SHALL give each eligible active part the same confirmed-only profile read and suggestion rights. No part SHALL have a direct profile write. The declaration MUST leave project memory locations, per-project consent, recipient authorization and the human decision over every suggestion intact.

#### Scenario: A personal destination is approved

- **WHEN** two eligible parts in an enabled project ask to use an existing preference
- **THEN** both can use the same confirmed preference and suggest a sourced correction
- **AND** no entry awaiting confirmation, including a direct addition from another policy, enters either request

#### Scenario: The project has no active personal grant

- **WHEN** a project is new, personal access is off or the recipient has changed
- **THEN** the part receives neither personal profile material nor a profile suggestion tool
- **AND** project notes retain their original location
