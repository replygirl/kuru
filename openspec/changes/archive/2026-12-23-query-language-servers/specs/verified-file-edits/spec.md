## ADDED Requirements

### Requirement: Diagnostics accompanying successful changes

Kuru SHALL compare available language diagnostics for successful edits of configured files under the same language and file permissions as an explicit query. New errors and warnings SHALL accompany the successful result. Missing or failed diagnostic work SHALL preserve the edit outcome.

#### Scenario: Changed errors and warnings

- **WHEN** a permitted edit introduces two diagnostics alongside one unchanged warning
- **THEN** the edit result presents the two new diagnostics without claiming the unchanged warning as new

#### Scenario: A server fails after writing

- **WHEN** the file change has succeeded and a server cannot produce diagnostics
- **THEN** the result identifies the successful change and the unavailable diagnostic evidence independently

#### Scenario: A notification arrives late

- **WHEN** an unversioned diagnostic for the same file arrives after an edit
- **THEN** direct queries flag the report as unverified and the edit comparison uses only version-matched reports or responses to the corresponding pull requests
