# Spec Delta

## ADDED Requirements

### Requirement: Separate profile and common prompt versions

Kuru SHALL identify each resolved mode by a deterministic SHA-256 of its declaration, resolved choices, instructions and named compiled policy revisions. It SHALL compute a separate SHA-256 for shared prompt wording. An optional author label MUST accompany the digests and MUST NOT substitute for them. The version SHALL stay outside serialized parts and model requests.

#### Scenario: Editing one mode

- **WHEN** a declaration, default, role set, part instruction, relationship rule, part model or effort, or dream prompt changes
- **THEN** the mode digest changes even with the same label and the common digest stays fixed

#### Scenario: Compiled behavior changes

- **WHEN** a named compiled policy's behavior golden changes
- **THEN** its existing revision fails the guard and adopting the new revision changes the mode digest

#### Scenario: Editing a shared rule

- **WHEN** the common peer rules, deliberation, speaking, consultation or compaction prompts change
- **THEN** the output of the shared digest changes across modes while the profile digest remains independent

#### Scenario: Project instructions are separate

- **WHEN** only project instructions or skills differ
- **THEN** neither digest changes and request composition retains its existing prefix boundary and private context rules
