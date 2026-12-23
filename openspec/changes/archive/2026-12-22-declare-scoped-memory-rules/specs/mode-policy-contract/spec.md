## ADDED Requirements

### Requirement: Scoped memory in mode declarations

The reader SHALL support the same shared stores, visibility rules, consolidation plans and development tracks as a validated profile. It MUST reject inconsistent explicit proposal limits and identify independently invalid statements before activation.

#### Scenario: A time-limited restriction

- **WHEN** a serialized declaration withholds a shared store from its reader for a completed-turn interval
- **THEN** the reader loses access for that interval, the request omits the contents and access returns afterward without deleting the store.

#### Scenario: Multiple invalid choices

- **WHEN** invalid store recipients, visibility subjects, consolidation limits and development conditions are declared together
- **THEN** preflight identifies all affected statement paths and releases no profile.
