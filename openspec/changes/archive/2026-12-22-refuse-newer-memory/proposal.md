# Proposal

## Why

An unsupported newer project schema currently looks like an undifferentiated open failure. Some entry points can hide the version entirely, making safe recovery unclear and risking misclassification as damage.

## What Changes

Keep a named newer-schema refusal from direct admission through service, backup and CLI error paths. Report the observed and supported versions, preserved data and the need for a newer Kuru, with a cross-version executable fixture.

## Capabilities

### New Capabilities

### Modified Capabilities

- `versioned-memory` specifies the refusal and its propagation for project and usage data.

## Impact

Touches memory schema checks, the private service's compatibility boundary, CLI diagnostics, tests and memory docs. No downgrade or data migration is introduced.

## Surfaces

- [x] interactive — CLI refusal and recovery advice
- [ ] deploy
- [x] integration — versioned memory and private service compatibility
- [ ] agent-behavior
