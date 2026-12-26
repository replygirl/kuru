## Context

A Unix device number selects a live mount. On macOS the number can change
while the original directory and its inode remain. A replacement volume
can reuse that inode. Stripping the mount number would let it claim a
workspace decision belonging to a different volume.

## Decisions

Read the macOS volume UUID from the already retained object descriptor
through the platform package. Bind persistent decisions to both the volume
and object. Keep the live native identity checks for locks and in-flight
authority. If no reliable volume ID is available, retain the existing
mount-scoped identity. Keep unrelated platform formats intact.

## Integration contract

Use the platform's checked handles and a pinned safe macOS dependency.
Exercise synthetic account names and records through existing isolated
fixtures. Never inspect personal credentials or infer a previous mount
number from a directory name. No provider exchange changes.

## Risks / Trade-offs

Old records contain no volume UUID. Never promote an inode match or
guess a historical account. Require review again for unverified bindings
and preserve local logout for exact reachable legacy addresses. Cache
stable lookups on retained objects if they recur in a hot path.
