# Spec Delta

## MODIFIED Requirements

### Requirement: Condition inspection and input
The registry SHALL expose idle controls for inspecting the modeled condition, supplying a declared signal and selecting an available frame. The controls SHALL identify modeled data and SHALL NOT infer personal attributes or activate an undeclared source. Explicit reset SHALL restore declared inputs for the selected scope using the observed revision and MUST preserve existing holds and records of unknown format.

#### Scenario: A person supplies a signal
- **WHEN** a named signal and an explicit confidence are submitted while idle
- **THEN** the person can inspect the signal, estimate, confidence and rule separately without creating a provider turn.

#### Scenario: A mode replaces a saved signal or frame
- **WHEN** the saved inputs no longer fit the current declaration
- **THEN** ordinary reads report the mismatch and offer `/condition reset`
- **AND** a successful reset reports the scope and current defaults without sending a prompt or asserting a new signal.

#### Scenario: Unknown or changed data
- **WHEN** reset encounters an unknown record shape, uncertain signal history or a competing write
- **THEN** it refuses to overwrite the record.
