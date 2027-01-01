# Spec Delta

## ADDED Requirements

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
