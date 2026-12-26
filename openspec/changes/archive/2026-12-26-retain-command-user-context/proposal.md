# Proposal

## Why

Copying a suggested login, approval or seal command can silently select the ordinary data directory after a launch with a different base. Paging a check-in history can similarly drop the selected local user.

## What Changes

Retain the selected user in follow-up commands and require the same data directory when one was supplied, without printing a private path. Direct history readers to reuse their invocation and update the cursor.

## Capabilities

### Modified Capabilities

## Impact

Human CLI and doctor guidance, the corresponding invocation fixtures, and usage guidance. No change to account authority, storage roots, flags, or machine-readable report fields.

## Surfaces

- [x] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
