## MODIFIED Requirements

### Requirement: Revision-pinned active memory export

Kuru SHALL export all `messages` and `state` rows read-only, without a provider, at one supported committed `main` revision. Preserve message content and state outside declared exclusions. Exclude dirty work, candidates, prior revisions, operational or authority tables and native continuations with linked provider IDs. Count excluded continuations. Unsupported schema, invalid identifier or JSON, cursor mismatch, query failure or count mismatch MUST fail export.

#### Scenario: Captured main stays coherent while it advances
- **WHEN** an export captures active `main`, a writer then advances `main`, and
  an unpromoted candidate or dirty working state exists
- **THEN** every export page and count comes from the captured committed hash,
  with no later, candidate, or dirty record included

#### Scenario: Signed and unknown application records survive pages
- **WHEN** stored messages include signed sequence boundaries and unknown
  namespaces while state includes unknown JSON fields and keys across page edges
- **THEN** each `messages` and `state` row appears exactly once in stable order
  with its unchanged storage identity and payload outside the native exclusion

#### Scenario: Export reader cannot cross snapshots
- **WHEN** an application reuses a page cursor with another captured snapshot
  or a later page/schema read fails
- **THEN** the read fails before a successful complete export is reported

#### Scenario: Checked export reader

- **WHEN** Kuru opens an active export
- **THEN** it rejects candidate views, captures the active revision once and retains a validated commit-qualified pool resolving to that exact revision through all pages
- **AND** it never drops an application record or dumps an internal table dynamically

#### Scenario: Paged payload and exclusion accounting

- **WHEN** the reader emits application records
- **THEN** it pages messages in signed sequence order and state in binary key order, uses a distinct first-page cursor and releases SQL connections between bounded queries
- **AND** it retains each signed message sequence, exact UTF-8 namespace, role, content, exact state key and parsed JSON value outside the linked-ID exclusion
- **AND** it verifies final emitted counts against the committed counts and reports the number of excluded private continuations without reading their payloads into export
