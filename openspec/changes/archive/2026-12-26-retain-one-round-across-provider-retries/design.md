# Design

## Context

A schema-checked speaker without persistent history can use a bounded exchange from the current answer. A permitted retry at another configured provider duplicates the request. Treating each attempt as a new utterance duplicates evidence, and one mutable reference cannot safely follow both requests.

## Decisions

Retain a read-only view of earlier rounds and one shared slot for this round's sanitized inputs. Only a request without history needs to fill the slot. Append those inputs once after successful completion and before constructing correction feedback. Retain the existing privacy filter, actor, progress, accounting and command limits. A live tool receipt still cannot move to another route.

## Agent behavior

A correction uses only the current speaker's evidence, with tool results converted to data and tools unavailable during the correction. A fallback cannot grant new destinations. Remote participants cannot confirm the local user's provider choices. Only the existing local review can grant them.

## Integration contract

The CLI supplies the checked answer schema and any prior local recipient decision. The runtime owns identity, grants and retry order, while each connector selects the request shape its own model advertises. Loopback HTTP fixtures use synthetic provider names and store only their own grant for the exact project. Neither account IDs nor service schema versions change.

## Risks / Trade-offs

A missing destination grant or a failed dispatch must not start an alternate hidden operation. Use isolated, explicitly preauthorized test recipients for successful gateway delivery and retain denial cases. Exercise per-actor settings, answer formats, refusal, retry, cancellation, and gateway delivery under the shared runtime.
