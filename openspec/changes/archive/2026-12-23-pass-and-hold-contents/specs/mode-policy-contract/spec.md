## ADDED Requirements

### Requirement: Checked accounts and directed transfers

A mode MAY declare ties between accounts of an event or person, carried contributions and conditionally held messages. The runtime SHALL reject attempts to disguise a source or read another holder's private record, naming the statement and rule. With no declarations, shared wording and delayed delivery require no additional work.

#### Scenario: Independently selectable policies

- **WHEN** a mode declares a tie, a carry or a hold independently
- **THEN** writing it out and resolving it again preserves its name, participants, status and condition where applicable
- **AND** silent units may affect state matching but cannot become senders or holders

#### Scenario: Refusal at declaration

- **WHEN** a declaration misattributes the source, requests private access, gives an absent account an item, repeats a slot, names an invalid participant or uses an unknown condition
- **THEN** resolution returns an attributable refusal before admission
