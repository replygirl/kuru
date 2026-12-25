# Proposal

## Why

While a mixed dream is published, each memory owner refuses ordinary requests through an admission gate. That refusal had no type of its own and reached the client as a storage failure, which stands for a write that may or may not have happened. Another session's write was therefore reported as uncertain and that session was fenced, although the owner had never started the write. A refused session switch was worse: the client marked its current session's presence as lost.

Two related defects came from the same gate. An owner asked to retire while a decision was pending failed the request instead of answering it. That failed macOS job 160045023948 intermittently. A dream step also gave up as soon as any ordinary request was running, which cancelled the whole dream.

## What Changes

- A request that the gate refuses gets its own typed answer. It counts as definite, because nothing was attempted.
- A refused session switch keeps the current session, and a refused turn admission leaves no turn marked active.
- Idle retirement no longer passes the gate. It touches no memory, it still declines while another client is attached, and a pending decision outlives its owner.
- A dream step waits for requests that were already admitted. New requests are refused at once while it waits.
- The private protocol moves to 2.19 for the new answer.

## Capabilities

### New Capabilities

### Modified Capabilities

- `project-memory-service` — states what a request refused during joint publication means, and that admitted requests finish first.

## Impact

`Gate` in `packages/kuru-memory/src/joint.rs`, the fault mapping and gate placement in `service/rpc.rs`, session selection in `facade/driver.rs`, turn admission in `packages/kuru-runtime/src/engine.rs`, the protocol minor and its pin, and `docs/memory.md`. The decision record, its recovery, the phases and the store locks do not change.

## Surfaces

- [ ] interactive
- [ ] deploy
- [ ] integration
- [ ] agent-behavior
