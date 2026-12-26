## ADDED Requirements

### Requirement: Interrupted project sealing
Kuru SHALL bind sealing intent to the exact project, original and private stage identities before moving any project. The maintenance owner SHALL retain startup and native lifecycle authority through publication and retirement. Interrupted work SHALL exclude fresh creation, purge and restore until the authoritative copy is known. Unknown or substituted identities MUST NOT be removed or installed.

#### Scenario: Interruption before publication
- **WHEN** reconstruction is unfinished or the original moved aside before replacement
- **THEN** checked recovery under the startup lock preserves or restores the same original and retires only the identified private stage

#### Scenario: Interruption after publication
- **WHEN** the validated protected directory is active but predecessor retirement did not finish
- **THEN** the protected copy remains authoritative, the pending cleanup stays visible and an explicit retry authenticates the replacement before retiring the exact old copy

#### Scenario: Repeated completion
- **WHEN** a retry finds that removal already completed
- **THEN** Kuru verifies the active owner and finishes the journal without replaying conversion, rotating the key or changing history
