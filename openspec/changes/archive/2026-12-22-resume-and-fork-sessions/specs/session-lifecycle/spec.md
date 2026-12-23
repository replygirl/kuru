## ADDED Requirements

### Requirement: Repeatable complete session traversals

Each listing, export and fork boundary traversal SHALL read one captured project revision through completion despite concurrent writes. Listing MUST use matching label, order, mode and runtime state. Presence is a separate live observation. A captured traversal MUST NOT grant a driver or authorize a write.

#### Scenario: Live writes between pages
- **WHEN** another session commits between pages or before the listing joins its runtime metadata
- **THEN** the listing, export and boundary rows each cover exactly their captured revision with no new record, omitted prefix or mixed state

### Requirement: Progressing public history

A validated public traversal or fork SHALL have no fixed elapsed limit while advancing. A stalled query, broken chain or cycle MUST fail. Publication MUST still validate current ownership, source and settlement and commit at most one child per request.

#### Scenario: Deep and concurrent forks
- **WHEN** independent requests select the oldest, middle or newest settled turn, including on another fork
- **THEN** each successful child has exactly the selected public prefix and distinct identity, and an interrupted write reconciles to that single child or no child

### Requirement: One session picker with named forks

Bare `/resume` and `/sessions` SHALL open the same picker. Exact resume MUST remain available. Picker boundaries SHALL show bounded public words and speaker when present. A person can choose a name before creation or accept a source-derived default. Listings SHALL present readable single-line names and keep stable identities for actions.

#### Scenario: Browse and name without losing the draft
- **WHEN** a person opens the picker over an unsent draft, chooses a settled turn and enters a name
- **THEN** the new session shows that name on the next listing and explains the shared project memory, and cancelling the editor leaves the draft and source unchanged
