## Why

The live mode grader rejects valid relative reads and can credit a lookup made before a missing-file response. The meter can also admit more paid requests when an earlier transmission returned unverifiable service or usage evidence.

## What Changes

- Compare relative file components consistently with the tool host and require recovery after the failed read.
- Halt new admissions and subsequent trials on unverified transmissions. Keep prior reservations and independently settle in-flight requests.
- Exercise the boundaries through loopback and scripted runtime tests.

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

Test-only trial transport in kuru-connectors, mode grading in kuru-runtime, and the contributor evaluation instructions. No production provider or runtime changes.

## Surfaces

- [ ] interactive — unchanged
- [ ] deploy — unchanged
- [x] integration — enforce trial response accounting
- [ ] agent-behavior — unchanged
