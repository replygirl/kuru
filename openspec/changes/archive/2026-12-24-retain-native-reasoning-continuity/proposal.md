# Proposal

## Why

A part loses its native reasoning continuity at the end of a tool round or when the process exits. A resumed conversation should let the same part continue from its own work while the original history, route and model remain eligible.

## What Changes

- Commit a bounded private continuation with a successful turn-bound assistant message, its readable summary records and any pending tool marker. Keep one copy of visible text, tool calls, results and readable summaries.
- Rejoin complete native groups to the producing part's admitted, unsummarised history on a later request. Enforce the same session, account, route and model after restart and on a safe retry. Exclude compaction, dreaming and other producers.
- Measure optional groups against the actual request allocation and transport limit. Omit whole groups and report counts. On an explicit item rejection before output, continue once without stored items and surface a brief notice.
- Preserve the records in project backups, explicit purge and sealing transitions. Count exclusions in memory export. Keep opaque bytes off transcripts, diagnostics, ordinary messages, exported data and peer prompts.
- Exercise the private wire, native request sequence, exits, retry and privacy boundaries with managed memory, fake issuers and the real terminal. Update relevant provider, memory and architecture guidance.

## Capabilities

### New Capabilities

- `native-reasoning-continuity` defines durable native records, scope and replay.

### Modified Capabilities

- `content-block-messages` keeps the opaque record outside all content projections.
- `context-usage-accounting` measures optional groups alongside mandatory live input.
- `versioned-memory` reports private continuation exclusions in a revision-pinned export.
- `provider-tools` distinguishes immediate tool continuation from a verified historical group.

## Impact

Native OpenAI connectors, actor request and settlement, bounded context reporting, the managed memory schema and private protocol, storage sealing, export manifest, backup and migration fixtures, local notices and documentation. No new credential source, provider SDK, model authority, transcript format or live service dependency.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
