## ADDED Requirements

### Requirement: Approve the complete ordered API key pool

Workspace approval for a configured pool SHALL bind every configured variable name and its order, the selected provider, protocol, endpoint and supplying origins. The application MUST defer credential lookup to the authorized connection, keep inactive variables dormant and preserve fixed account actions.

#### Scenario: An automatic source changes a later credential

- **WHEN** a project adds, removes, replaces or reorders a reserve variable
- **THEN** previous approval no longer applies even when the first name and endpoint stay identical
- **AND** no credential is read or request sent under that old approval

#### Scenario: Replace key material

- **WHEN** the person rotates a configured value outside Kuru
- **THEN** the value cannot change or enter the manifest and the next operation resolves it through the reviewed name
