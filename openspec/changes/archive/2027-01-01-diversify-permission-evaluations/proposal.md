# Contrast permission decisions across unseen task families

## Why

The original permission comparison has 24 shared actions and eleven follow-ups already used for tuning. Repeating those examples overstates what we know about unfamiliar requests and mixes model decisions with actions Kuru refers to a person first.

## What Changes

- Add independently authored synthetic proposals, with complete scenario families confined to one band, and deterministic sampling for test binaries.
- Check the evidence, reference labels, partition boundaries and policy baselines offline. Measure actual eligibility separately from reviewer answers.
- Preserve the original comparison, historical identifiers and the separate harness experiments.

## Impact

Connector test fixtures, the runtime permission evaluation and developer guide change. Tests pass inert proposals through existing policy without starting a tool or contacting a provider. There is no change to interactive decisions, the paid workflow or the shipped executable.
