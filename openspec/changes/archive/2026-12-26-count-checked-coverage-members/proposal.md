# Proposal

## Why

The generated coverage fixture emits an executable for every checked workspace member. Adding the gateway makes two ledger tests fail because their expectations still assume eight packages.

## What Changes

Assert the exact rebuild, executable and test totals against the independent workspace inventory and per-executable fixture size. Keep the missing-member checks and the coverage threshold intact.

## Capabilities

### Modified Capabilities

## Impact

Test expectations in the delivery coverage orchestrator. No change to coverage execution, test selection or release behavior.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
