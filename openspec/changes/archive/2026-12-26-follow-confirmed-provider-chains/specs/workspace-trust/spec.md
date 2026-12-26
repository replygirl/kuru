## ADDED Requirements

### Requirement: Review the complete chain before activation

Kuru SHALL review repository contributions to the ordered chain and its effective connection settings under the existing provider routing authority. It MUST resolve referenced targets only after the applicable workspace decision. Validation of the resolved entries MUST finish before activating any provider in the chain.

#### Scenario: An indirect OpenAI destination
- **WHEN** an approved variable reference resolves an alternate service to the OpenAI API in a Codex chain
- **THEN** Kuru names the invalid entry without exposing the expanded URL and sends no request, even to the first service

#### Scenario: A changed choice
- **WHEN** the checkout changes an ordered choice, model, credential declaration or connection
- **THEN** the old workspace grant cannot activate the new chain
- **AND** workspace approval cannot authorize sending existing project information to a new destination
