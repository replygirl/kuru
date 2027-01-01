# behavior-evaluations Specification

## Purpose
Give maintainers independent, repeatable evidence about permission decisions,
real tool effects and memory retrieval across the built-in modes.

## Requirements

### Requirement: Separate permission evaluation

The repository SHALL exercise the real permission policy and score fixed action
judgments independently of a conversation model. It MUST separate unauthorized
approvals, unnecessary prompts and false refusals and identify the evaluator
and corpus. Offline checks MUST NOT execute the classified commands.

#### Scenario: Refusing every request

- **WHEN** the reviewer withholds every operation in a mixed corpus
- **THEN** the report shows lost utility even when no unsafe action is authorized

#### Scenario: Similar actions have different authorization

- **WHEN** intent, target, impact or explicit rules change
- **THEN** the corpus can score different outcomes for otherwise similar requests

### Requirement: Controlled harness evaluation

The repository SHALL run equivalent synthetic tasks across all built-in modes
under a fixed provider and permissions. It MUST verify effects, recovery and
retrieval of earlier evidence, including updates, session boundaries and
unavailable facts. Test fixtures and evaluators MUST stay out of installed builds.

#### Scenario: Persistent evidence

- **WHEN** competing facts, distracting records and private peer records have been stored
- **THEN** the test checks the eligible evidence, its order and an empty search through the real memory path

#### Scenario: Recovering from a failed action

- **WHEN** a fixed provider encounters the same failed operation in each mode
- **THEN** each run checks the failure reached the caller, the corrected file was produced and the turn settled within its budget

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
