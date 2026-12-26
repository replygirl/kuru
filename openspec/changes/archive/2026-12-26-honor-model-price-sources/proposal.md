# Proposal

## Why

A model served by a named provider can have different limits and rates from an identically named model on another service. Users need to see where each fact came from so they can evaluate the window used for compaction and the cost recorded for past work.

## What Changes

- Allow a provider section to declare optional model facts and decimal USD rates. Validate every section, even when another provider is active.
- Prefer validated live metadata and the matching bundled record. Label fallback declarations as configured assumptions and keep unresolved prices unknown.
- Apply facts to request sizing and tool offers. Retain one price schedule per invocation and separate estimates by origin in session and part views.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `configuration-schema` defines bounded per-model declarations in provider sections.
- `model-catalog` resolves per-field sources without implying availability.
- `context-usage-accounting` preserves distinct price bases in durable usage and terminal totals.

## Impact

Core configuration, published schema, catalog enrichment, provider listing, runtime context and tool offers, usage ledger reads, the private protocol pin, CLI and terminal reporting, docs and fixtures. Add optional fields to existing records with defaults for older data. Existing credentials, selections, storage tables and network protocols are unchanged.

## Surfaces

- [x] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
