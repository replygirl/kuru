# Design

## Context

The npm client acknowledged the first v0.13.0 upload around 05:21:55 UTC. The public package revision changed at 05:24:47 UTC, after all five confirmation reads. The published SHA-512 matched the candidate. Repeating the write risks a conflict while that revision propagates.

## Decisions

Read immediately and keep the current short backoff. After client success, also read after 15 seconds and then every 30 seconds for a total of ten minutes of scheduled waits per version. The interval caps registry traffic and the first matching view advances immediately. Keep the short window after a client error so an access failure remains promptly actionable.

## Risks / Trade-offs

A registry outage can still stop a release. Each read retains its own 30-second timeout. Stop on unavailable metadata, inconsistent digests or a newer release. A valid older inventory may be retried, never used as authority for another upload.

## Operational surface

The existing hosted Ubuntu Release job runs the pinned Node and npm client in the npm environment. Its OIDC identity stays confined to the single publish process per missing version. No extra permissions or install steps.

## Integration contract

Poll the same public package document with `?write=true` and the existing cache controls. Require the candidate integrities for the new version and all previously matched versions together. Preserve the launcher and latest-tag checks. The loopback registry reproduces successful writes that remain invisible for minutes without spending that time in tests.
