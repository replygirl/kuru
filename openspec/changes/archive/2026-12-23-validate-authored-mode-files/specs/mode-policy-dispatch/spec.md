## ADDED Requirements

### Requirement: Reviewed authored mode activation
Kuru SHALL capture user and reviewed project definitions once per invocation. A project definition MUST be covered by workspace trust. Selection, resume, switching, dreaming, recovery and inspection MUST use the requested identity. If its file is absent or unusable, public history MUST remain accessible and a turn MUST be refused without substituting another mode.

#### Scenario: Change or remove the selected mode
- **WHEN** a reviewed project file changes or a saved mode is unavailable
- **THEN** fresh review precedes new project authority, the terminal offers repair or another choice, and the CLI can still list and export the saved conversation.

#### Scenario: Inspect a profile
- **WHEN** a person inspects the available modes or the current mode
- **THEN** Kuru reports source, availability, defaults, contested claims and departures, and labels an authored profile with its own title.

### Requirement: Reconcile edited authored parts
The memory owner MUST reconcile file membership by stable identity, preserve retirement and dream additions, archive missing parts reversibly and keep earlier memories and renamed modes separate. An active session MUST NOT consume an instruction it did not review. An incompatible stored definition MUST stop the next turn before inference. A launch MUST NOT replace a definition that another launch adopted after it started or last opened that mode.

#### Scenario: Revision and dream undo
- **WHEN** a file edits wording, adds or restores an identity or removes one after a dream
- **THEN** current file text follows that identity, archived histories survive, dream changes remain unless undone and undo never restores older file wording.

#### Scenario: Undo between file edits
- **WHEN** a dream is undone after later launches have added and withdrawn an identity
- **THEN** the pool keeps what each launch supplied and paused, and a later file that restores the identity makes it active again.

#### Scenario: A withdrawn relationship kind
- **WHEN** a file no longer admits the kind or members of a stored relationship
- **THEN** the mode stays usable, the relationship leaves routing and focus with its sides and history kept, and it returns once a later definition admits it.

#### Scenario: Concurrent sessions
- **WHEN** another launch reconciles different instructions for the same identity
- **THEN** the earlier session detects the mismatch before running with any replacement instruction.

#### Scenario: Returning to an edited mode
- **WHEN** a launch switches or resumes into an authored mode whose stored definition another launch has changed
- **THEN** it keeps its current session, adopts nothing and asks the person to reopen
- **AND** a launch that finds the stored definition as it was at the start adopts its own reviewed edit.
