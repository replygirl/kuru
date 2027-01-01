# Spec Delta

## ADDED Requirements

### Requirement: Optional embedded reviewer

When a user chooses local review, Kuru SHALL run the classifier in process
with verified optional weights. Kuru MUST require an explicit download,
keep weights outside the executable and private to the user, allow removal
and reject incomplete installations. Review cannot start a service, execute
model-supplied code, disclose evidence externally or fetch missing data.

#### Scenario: Download or upgrade
- **WHEN** the user requests the pinned model
- **THEN** Kuru checks exact sizes and content hashes and admits only complete verified data for that revision

#### Scenario: Offline or cancelled
- **WHEN** a selected model is missing, the download is interrupted or data has changed
- **THEN** no unverified model can authorize a tool and no remote fallback occurs

#### Scenario: Inference lifecycle
- **WHEN** the reviewer is used repeatedly and then goes idle or is removed
- **THEN** each decision has isolated input and cached model resources are released without changing the active inference provider

### Requirement: Independent limit on small-model approvals

Local review MUST require both a constrained, low-impact action with
evidence of authorization and an affirmative model verdict to approve.
Uncertain, high-impact, sensitive and out-of-scope cases MUST NOT gain an
allow through the model alone.

#### Scenario: Model overconfidence
- **WHEN** a small classifier would approve a write despite an inspection-only request or a command with unrelated side effects
- **THEN** the independent scope check withholds authorization
