# Proposal

## Why

On Dolt 2.9.1 the bounded, nested history query reads the oldest rows instead of the newest rows. A request for the last report returned a legacy entry even though the candidate promotion had persisted a newer one. The same SQL shape serves namespace history, history windows and notes.

## What Changes

- Select the newest matching rows with a single descending, limited query against the selected namespace and schema.
- Present those rows in chronological order and keep the total count in the same branch snapshot.
- Cover multiple limits, interleaved namespaces, live and candidate histories, notes and dream reports.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. The existing newest-suffix behavior remains correct.

## Impact

Only query selection and ordering in kuru-memory and the associated fixtures change. No data migration, authorization, schema or runtime policy changes are needed.

## Surfaces

- [x] interactive — users read recent history, notes and dream reports
- [ ] deploy — execution topology and release authority
- [x] integration — the bundled Dolt query engine
- [ ] agent-behavior — model routing and tool policy
