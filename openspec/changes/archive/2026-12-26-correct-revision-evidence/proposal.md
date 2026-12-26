# Proposal

## Why

The batch rollback fixture rejects a long label before opening its transaction. History mislabels Kuru imports and reconciliation commits as unrecorded and treats any failed schema read as an unsupported version. Each path gives misleading evidence about what an engine operation actually established.

## What Changes

Exercise rollback with a duplicate durable operation after the batch writes. Recognize Kuru storage subjects in both revision inspection and protected replay, preserving unknown and attributed history. Limit an unsupported historical schema refusal to an absent schema or a version outside the supported range. Keep engine failures and elapsed budgets distinct.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The changes affect memory package fixtures, storage provenance and historical selection, with clarification in the memory reference. The existing contracts remain correct. No schema, wire, authentication, runtime selection or command changes are needed.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
