# Proposal

## Why

The public Dolt digest lookup can return GitHub’s structured Not Found response for an archive with no published attestations. The helper treats that response like an interrupted request and cannot produce a receipt for the pinned release. Existing predicate tests also leave the actual verification arguments unchecked.

## What Changes

Recognize a missing public digest listing only after verifying the selected release and its archive. Distinguish that response in the receipt and continue to reject malformed, denied, partial or failed evidence. Check the signer, source and bundle arguments for both release predicates.

## Capabilities

### Modified Capabilities

## Impact

Delivery verification helpers and their fixtures, plus the maintainer refresh guide. No release, tag, pin or runtime change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
