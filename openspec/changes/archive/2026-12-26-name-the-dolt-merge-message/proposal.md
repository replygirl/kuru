# Proposal

## Why

Dolt uses `-m` for a merge message and also for renaming a branch. Kuru's source check reserves the short flag for the code that has proved branch sessions ended, so the new merge message triggers that check.

## What Changes

Use the equivalent `--message` spelling in the ordinary candidate merge in `candidate_reconciliation.rs`. Keep the message and revision as separate bound arguments. Preserve parent order, the exact revision description, conflict handling and rollback. Keep the branch procedure check intact.

## Capabilities

### Modified Capabilities

## Impact

One call to the bundled Dolt merge procedure in kuru-memory. No change to user commands, stored data or the branch admission rules.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [ ] agent-behavior
