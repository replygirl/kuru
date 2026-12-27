# Proposal

## Why

After parent exit the trusted Windows updater reports `complete` even when it
saved a pending receipt because removal of the old image failed. The same
trace can therefore describe a retired oversized receipt or a retained one.

## What Changes

Report `old_image_cleanup_pending` when the helper saved that outcome. Require
the corresponding terminal trace and file state for the blocked and normal
large-local update fixtures. Preserve the existing live-parent outcome.

## Capabilities

### Modified Capabilities

## Impact

Only the helper trace and delivery tests change. No changes to update decisions,
release limits, installation authority, recovery, timings or on-disk formats.

## Surfaces

- [ ] interactive — the helper writes a bounded internal diagnostic
- [ ] deploy — no topology change
- [ ] integration — no third-party contract change
- [ ] agent-behavior — no agent behavior change
