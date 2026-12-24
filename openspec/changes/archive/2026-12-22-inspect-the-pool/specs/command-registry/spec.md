## ADDED Requirements

### Requirement: Registered pool inspection

The interactive registry SHALL expose `/parts` and `/relationships [ID]` through help, completion and typed dispatch. When busy, `/parts` MUST show an immediate active roster from the terminal's current state. The relationship picker MUST wait for deliberate submission from idle with a visible refusal that keeps the busy draft editable.

#### Scenario: Inspect while a turn runs

- **WHEN** someone opens the active roster and then tries to select a relationship during a turn
- **THEN** the roster is available without waiting for the harness, the relationship request stays in the draft and neither is queued.
