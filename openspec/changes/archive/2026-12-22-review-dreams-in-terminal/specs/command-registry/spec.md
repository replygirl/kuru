## ADDED Requirements

### Requirement: Registered dream inspection

The interactive registry SHALL provide `/dreams [BRANCH]` for reading the live log or inspecting one candidate. It MUST keep busy inspection and interactive `/undo-dream` in the draft with an explanation. Explicit `/dream` SHALL still run a dream with the ordinary queue and automatic publication policy.

#### Scenario: Someone opens the controls while busy

- **WHEN** a turn is running and someone submits a review or undo request
- **THEN** the draft stays editable and no selection or action joins the queue.
