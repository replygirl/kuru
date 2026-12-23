# Spec Delta

## ADDED Requirements

### Requirement: Headless subscription destination refusal

Headless runs SHALL require usable credentials and a recognized project destination without prompting. An unconfirmed account change MUST fail with a structured refusal naming the change and how to approve it in the terminal. Headless execution MUST NOT grant an approval, disclose account details or send project content to the unconfirmed account.

#### Scenario: First and repeated use
- **WHEN** the first invocation establishes the initial destination in a verified empty project
- **THEN** a later invocation with that same account can proceed without interactive approval.

#### Scenario: Changed destination
- **WHEN** a later run under another account requests an existing or fresh session
- **THEN** the caller receives a refusal with terminal instructions before new provider or tool work. Exact local retries never trigger new inference.
