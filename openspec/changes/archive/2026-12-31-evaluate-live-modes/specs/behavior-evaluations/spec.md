# Spec Delta

## ADDED Requirements

### Requirement: Live mode evaluation

A maintainer SHALL be able to measure a fixed real model across the built-in modes on equivalent isolated coding and memory tasks independently of automatic permission decisions. Each outcome MUST be scored against observable effects or a fixed answer key, with the model, settings, task version and mode visible. External comparisons MUST disclose differences in the model, tasks, scoring and controls.

#### Scenario: A successful reply with a wrong effect
- **WHEN** a model claims to have finished without producing the expected files or without preserving the required old and new facts
- **THEN** the relevant check fails even if the model reports success

#### Scenario: A failed or incomplete trial
- **WHEN** a run loses a provider response or a trial cannot complete
- **THEN** it marks the missing evidence separately from task quality, retains the cost reservation and closes owned memory before removing the workspace

#### Scenario: Spending control
- **WHEN** paid evaluation lacks a trusted manual dispatch, a dedicated key, an eligible request, or remaining budget
- **THEN** no such transmission occurs and normal offline checks require no paid service
