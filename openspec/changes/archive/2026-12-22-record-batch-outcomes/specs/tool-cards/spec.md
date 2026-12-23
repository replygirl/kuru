# Spec Delta

## ADDED Requirements

### Requirement: Per-call interruption and control

Interactive cards SHALL retain a completed call's outcome across interruption, distinguish cancellation, unstarted and unknown outcomes, and offer a control to stop one running parallel read. The control MUST select the exact active admission and MUST NOT cancel an unrelated call or a whole turn if the selection is stale, serial or already settled.

#### Scenario: Two read cards on interruption

- **WHEN** the user interrupts a wave after a completed card frame appears
- **THEN** completed terminal frames show the completed call alongside its cancelled sibling

#### Scenario: Selection refers to a previous admission

- **WHEN** a previously selected read is no longer running and a later call reuses its provider call ID
- **THEN** a stale cancellation request cannot affect the later call
