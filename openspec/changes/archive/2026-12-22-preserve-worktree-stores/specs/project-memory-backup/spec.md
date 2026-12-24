# Project memory backup

## ADDED Requirements

### Requirement: Native backup of a separate worktree store

For a named earlier worktree store Kuru SHALL capture a checked native image using the store's own physical identity and exact historical project scope. A dedicated owner MAY expose only the native backup operation. It MUST refuse competing ownership and missing or replaced stores, retain cleanup authority, skip migration and recovery writes, and use ordinary checked validation and publication.

#### Scenario: Preserve an older store
- **WHEN** the user requests backup of a worktree's separate store before any upgrade
- **THEN** independent verification succeeds on the original schema and the source's revision remains unchanged. The shared project supplies neither data nor provenance.

#### Scenario: Publication is unavailable
- **WHEN** a competing owner holds the store or cancellation prevents completion
- **THEN** Kuru refuses publication and never elects a service, replays capture or writes session data.
