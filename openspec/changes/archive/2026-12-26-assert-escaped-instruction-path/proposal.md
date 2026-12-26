# Proposal

## Why

Windows job 160799155593 timed out with the nested trust prompt and all of its choices on screen. The fixture expected one literal path separator, while the trust report escapes each backslash when displaying an instruction source.

## What Changes

Match the escaped native separator in the full relative instruction name. Keep the current deadline, terminal prompt, numbered choices, explicit consent and provider continuation assertions.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Only the shared plain terminal fixture in `apps/kuru-tui/tests/support/plain.rs`. The display format and authorization policy are unchanged.

## Surfaces

- [ ] interactive — unchanged product interface
- [ ] deploy — unchanged
- [ ] integration — unchanged
- [ ] agent-behavior — unchanged
