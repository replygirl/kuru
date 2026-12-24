# Spec Delta

## ADDED Requirements

### Requirement: Checked subscription destination for project context

Before sending existing project context to a new ChatGPT account Kuru SHALL require explicit affirmative terminal review once per canonical project, physical store and destination. Only a verified unused project MAY establish an initial destination without a prior approval. Persist only opaque project-bound evidence outside conversation data. Authentication and model listing MUST remain separate from content authorization.

#### Scenario: Reopen, resume or fork
- **WHEN** a project already has memory, including a pre-upgrade store, and opens under an unrecognized account
- **THEN** the conversation stays readable and no content reaches the provider before confirmation. Declining preserves that state. Accepting continues the session and authorizes later sessions in this store under this account.

#### Scenario: Replaced store or ambiguous start
- **WHEN** a store was restored, remapped, already exists without reliable destination evidence, or another writer has consumed first-use eligibility
- **THEN** Kuru cannot infer prior approval from the current login, session labels or imported history.

#### Scenario: Idle login change
- **WHEN** the user renews their login
- **THEN** the connector can bind the checked new session only between requests. Same-account renewal keeps the conversation usable. A changed or superseded login cannot carry pending requests, authorize another account or fall back to API keys.
