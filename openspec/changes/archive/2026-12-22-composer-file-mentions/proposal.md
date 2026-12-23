# Proposal

## Why

A person writing a prompt has to leave the composer to look up project paths. Searching for a name should not attach contents, activate repository instructions, request permissions or force a running task to stop.

## What Changes

Open a bounded file and directory picker on a typed mention. Rank names by fuzzy match and insert the selected project-relative path. Show indexing, omission, error and truncation states. Keep protected entries, links, denied names and private state out in both ignore modes.

## Capabilities

### New Capabilities

### Modified Capabilities

- `interactive-composer` — typed mention navigation and draft-preserving insertion.
- `native-search-paging` — bounded names-only traversal using the existing tool root and permission policy.

## Impact

Connector enumeration, a runtime accessor for the checked host, terminal interaction and rendering, tests and docs. No provider calls, new actor tool, content attachments or stored permissions. No new dependency or data migration.

## Surfaces

- [x] interactive — composer, picker and keyboard behavior
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
