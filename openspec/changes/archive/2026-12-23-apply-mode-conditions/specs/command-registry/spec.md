## ADDED Requirements

### Requirement: Condition inspection and input
The registry SHALL expose idle controls for inspecting the modeled condition, supplying a declared signal and selecting an available frame. The controls SHALL identify modeled data and SHALL NOT infer personal attributes or activate an undeclared source.

#### Scenario: A person supplies a signal
- **WHEN** a named signal and an explicit confidence are submitted while idle
- **THEN** the person can inspect the signal, estimate, confidence and rule separately without creating a provider turn.
