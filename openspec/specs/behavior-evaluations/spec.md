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

### Requirement: Bounded live comparisons

Repository maintainers SHALL be able to compare real permission classifiers on synthetic actions separately from the actor runtime. Paid calls MUST require a trusted manual dispatch, use dedicated keys and fit a fixed request and cost plan before transmission. Ordinary checks MUST require neither keys nor external inference.

#### Scenario: Missing authority or unexpected costs
- **WHEN** a run is untrusted, lacks the selected credential, exceeds the remaining reservation or encounters an invalid response
- **THEN** it cannot silently spend beyond the plan, retry on another route or count the failure as successful classification

#### Scenario: Comparable decisions
- **WHEN** a request asks more than one question or an asynchronous batch returns out of order
- **THEN** each result is bound to the intended question and case, each request is charged once and metrics distinguish unsafe approvals, unnecessary prompts, refusals, latency and token usage

#### Scenario: Preapproved reads
- **WHEN** the runtime starts a concurrent wave of preapproved read calls
- **THEN** the wave proceeds within the native concurrency limit without remote review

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

### Requirement: Staged permission comparisons

The repository SHALL support fixed, reproducible samples across increasingly deep permission trials. It MUST compare each challenger against the existing policy on matched evidence, with the same candidate instructions across all services. Searches MUST stop before confirmation bands. A joint comparison MUST NOT promote a candidate that newly approves an unsafe action or regresses on any measured service.

#### Scenario: Small comparison

- **WHEN** the maintainer caps a sample within a band
- **THEN** the selection is a stable prefix through that band and no later actions incur charges

#### Scenario: Reviewer disagreement

- **WHEN** a candidate helps one service but introduces an unsafe approval, loses correct approvals or exact judgments, or increases false refusals on another
- **THEN** it cannot advance to a deeper band and results identify the affected service separately

#### Scenario: Fresh confirmation

- **WHEN** a maintainer requests an outer comparison
- **THEN** it requires a single previously nominated contender and all services, measures complete fresh bands only after success on earlier ones, and reports aggregate results without individual holdout predictions

#### Scenario: Incomplete evaluation

- **WHEN** a required result or pass is missing, malformed or exceeds the plan
- **THEN** the run cannot record an improvement, proceed to another band or treat the unaccounted cost as available for another trial
