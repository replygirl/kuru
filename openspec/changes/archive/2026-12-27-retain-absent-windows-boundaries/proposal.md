# Proposal

## Why

A Windows reservation uses the physical identity of its nearest existing
ancestor. While the remaining directories are absent, a case-sensitive
comparison can let a different spelling of a private data or user configuration
directory through an ordinary file check.

## What Changes

Compare the missing suffix one component at a time using Windows ordinal
case-insensitive comparison. Preserve exact retained identities, permit siblings
with different names and keep the Unix check unchanged.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

`kuru-platform` corrects the existing native-platform reservation guarantee in
`src/fs/exclusion.rs` and the audited Windows filesystem helper. The public API
and dependencies stay the same.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration — Windows filesystem names
- [ ] agent-behavior
