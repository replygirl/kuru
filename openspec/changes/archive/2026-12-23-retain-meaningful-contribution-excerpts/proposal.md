# Proposal

## Why

The counted truncation notice now reserves space for a worst-case byte count. A short count leaves enough space after four long drafts for a fifth fragment, sometimes only a notice. The selection test already detects the extra delivery and a marker alone cannot represent a peer's contribution.

## What Changes

- Require room for both ends of a clipped contribution as well as its truncation and redaction markers. Preserve complete small contributions whenever they fit.
- Test the encoded JSON limit, short values, multiple Unicode drafts and escape expansion. Keep all previous tool output limits.
- Exercise the integrated interaction, selection and expression paths with default stack sizes.

## Capabilities

### Modified Capabilities

## Impact

Runtime selection and the connector's bounded text projection. Public tool output and stored data formats are unchanged.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [x] agent-behavior
