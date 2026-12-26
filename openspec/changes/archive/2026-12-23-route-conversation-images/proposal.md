# Proposal

## Why

Kuru can prepare images and encode them in a subscription request. A local conversation still admits only text, so there is no way to carry those pixels through a turn, a retry and a later session under the same visibility decisions.

## What Changes

- Accept a bounded, ordered group of checked images with local user input. Keep the actual images in the admitted message and a content binding in its journal.
- Preserve images through retry, text rewrites, actor history, shared transcript context and compaction. Keep pixels out of human text, events and journal summaries.
- Preserve actor selection and use image-aware context estimates for both ordinary and compacting requests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `content-block-messages` carries checked images with their text through local turn admission and mode visibility.
- `session-lifecycle` identifies the exact submitted images during durable retry.
- `context-usage-accounting` bounds image-bearing history and mandatory input independently of text.

## Impact

Core block storage, connector image and sizing helpers, runtime local turns, actor projections, the memory view of rewritten input and focused documentation and fixtures. The Rust workspace's internal image payload gains a shared immutable representation. The serialized string, existing public turn format, private broker contracts and schema stay the same. Terminal and CLI capture, the part-facing image tool and clipboard access follow separately.

## Surfaces

- [ ] interactive
- [ ] deploy
- [x] integration
- [x] agent-behavior
