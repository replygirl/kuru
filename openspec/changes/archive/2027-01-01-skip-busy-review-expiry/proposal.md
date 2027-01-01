# Keep idle cleanup off the active review path

## Why

Continuous local permission evaluations began returning "local review busy" just after two minutes, even with one request at a time. The previous review's expiry can wait on a busy slot and reserve the next turn in the lock queue while a worker is refreshing the model.

## What Changes

Let an expired timer check the cache only if it is immediately available. An active review owns the slot and schedules its own expiry on successful replacement. Verify both uninterrupted sequential use and the existing idle cleanup and busy behavior.

## Capabilities

### Modified Capabilities

## Impact

Only the local permission reviewer in kuru-connectors and its tests change. No change to the public interface, idle interval, permission policy, or model files.

## Surfaces

- [ ] interactive — unchanged
- [ ] deploy — unchanged
- [ ] integration — unchanged
- [x] agent-behavior — available local reviews proceed after stale deadlines
