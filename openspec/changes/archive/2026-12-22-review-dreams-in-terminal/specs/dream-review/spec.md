## ADDED Requirements

### Requirement: Private terminal dream review

The terminal SHALL show checked live and staged dream reports in a draft-preserving overlay. It MUST show additions, retirements, moved stages, refusals with reasons and summary counts in readable form. It MUST identify open, conflicted, uncertain, resolved and missing selections and limit actions to the selected report's eligibility. Reading MUST NOT mutate memory, reveal private reasoning or require approval for automatic promotion.

#### Scenario: A staged record is missing evidence

- **WHEN** someone inspects an interrupted or uncertain candidate without a proved report
- **THEN** the terminal shows the recorded state, omits accept and reject and never infers publication from absence.

#### Scenario: Automatic publication

- **WHEN** a periodic, exit, headless or explicit dream goes live
- **THEN** the log shows its recorded decisions without any human approval step.

### Requirement: Explicit terminal decisions

The terminal SHALL accept on explicit request and ask once before rejecting a whole candidate including summaries or undoing the latest eligible membership or stage change while retaining summaries and later work. It MUST send the exact reviewed decision separately from inspection and display only confirmed outcomes. An unresolved action MUST offer a check of its original outcome and block further changes.

#### Scenario: The user declines

- **WHEN** a person cancels rejection or undo from confirmation
- **THEN** the inspected record stays visible and the candidate, live revision and membership stay unchanged.

#### Scenario: The decision changes memory

- **WHEN** the runtime confirms acceptance, rejection or compensation
- **THEN** the screen identifies the actual effect and the roster reflects any changed membership.

#### Scenario: The result cannot be confirmed

- **WHEN** a selection is stale or a reply goes missing
- **THEN** the screen reports refusal or uncertainty as appropriate and a later check never resends the action.
