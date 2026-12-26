# Proposal

## Why

Publishing a mixed dream needs a moment when neither memory owner is running an ordinary request. The owner checked for that moment once and gave up if any request was running, so one unrelated read could cancel a whole dream. Making the step queue for the gate is no answer by itself: a queued step stops every new request, and behind a long backup that would shut out other sessions until the backup ends.

## What Changes

- A dream step waits until the requests that are already running have finished. While it only waits, the owner admits other requests as usual.
- A step is refused at once if a backup is running, or if one starts while the step waits.
- The wait ends when the step's client disconnects or gives up, and leaves nothing behind on the owner.
- Cancelling a dream ends its wait at once. Before, the cancellation was only read after both owners were prepared.
- Other sessions can open both stores while a dream waits. An open used to try to settle the recorded decision, and failed because its coordinator holds the publication locks.
- Cancelling a dream that never closed an owner no longer needs a quiet moment there, so it settles even during a backup.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-service` — states how a dream step is admitted beside ordinary requests.

## Impact

`Gate` in `packages/kuru-memory/src/joint.rs`, the dream step and backup arms in `service/rpc.rs`, a client watch shared in `service/rpc/progress.rs`, publication and recovery in `facade/publication.rs`, the runtime's call in `dream/personal.rs`, and `docs/memory.md`. The private protocol, decision records, phases and store locks do not change. Recovery of a decision without a coordinator does not change either.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
