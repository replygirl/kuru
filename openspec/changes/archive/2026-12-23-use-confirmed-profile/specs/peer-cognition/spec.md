## ADDED Requirements

### Requirement: Distinct project and private memory receipts

A profile suggestion permission alone SHALL NOT suppress text beside a current project-only note. For a private or ambiguous memory action the runtime SHALL omit companion text and reasoning and retain only routing for affected memory calls. Historic context without audience evidence MUST use the conservative projection.

#### Scenario: Project-only note with a profile-capable peer

- **WHEN** a peer with only project note targets writes an ordinary project note
- **THEN** its current receipt can keep the text and the project arguments
- **AND** later provider history does not reuse those arguments or companions as fresh evidence

#### Scenario: Memory calls share a completion

- **WHEN** a completion mixes a project note with a private profile proposal or a potentially personal note
- **THEN** the stored call projection and restored provider history omit both sets of note arguments and companion text
- **AND** dispatch still checks the original arguments independently and keeps the call IDs paired with their receipts


#### Scenario: Standalone project consolidation

- **WHEN** a mode grants ordinary profile rights but keeps every note and store in the project
- **THEN** a standalone dream does not acquire a personal store or query its sharing permission solely for the profile
- **AND** Kuru still settles an uncertain write before starting that dream
