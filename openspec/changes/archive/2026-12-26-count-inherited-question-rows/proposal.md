# Proposal

## Why

After the source answers a public question, a fork can no longer search its inherited conversation. The lookup skips one raw line per addition, although an answer adds both the question and the reply.

## What Changes

Count the extra reply when positioning the fork's search in the source transcript. Exercise an answered question while the turn is pending and a dismissal before settlement.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

The memory store computes the source offset. A runtime regression exercises existing public transcript and scoped search guarantees. No data migration, protocol, permission or prompt change is needed.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
