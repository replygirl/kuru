# Proposal

## Why

A legacy database can contain projects whose directories are no longer in use. Importing them one at a time currently requires returning to each project or selecting a new destination, risking a mistaken remap.

## What Changes

Add `kuru memory import --all-projects` with complete inventory admission and independent exact-scope imports. Return one bounded outcome for every scope, keep unresolved row counts visible and resume safely on rerun.

## Capabilities

### New Capabilities

### Modified Capabilities

- `legacy-memory-import` adds an explicit bulk choice with the existing single-scope guarantees.

## Impact

Updates configuration source selection in kuru-core, CLI import orchestration, command tests and user documentation. Reuses the memory facade, admission and activation receipts. No new schema, dependencies or automatic migration.

## Surfaces

- [x] interactive — CLI selection, reports and interruption
- [ ] deploy
- [x] integration — checked SQLite/WAL snapshot and native Dolt activation
- [ ] agent-behavior
