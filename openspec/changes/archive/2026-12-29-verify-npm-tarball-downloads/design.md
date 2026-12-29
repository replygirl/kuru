# Design

## Context

The npm metadata endpoint confirmed the expected SHA-512 and tag while a GET of the advertised tarball still returned 404. npm tolerates an optional dependency fetch failure. A successful install exit code alone misses that failure.

## Decisions

Check every native archive just before the launcher step, including versions found during recovery. Read the complete registry inventory again before making the launcher current so a delayed download cannot hide a newer version or a lost record. Verify the launcher after confirmation, even on a rerun that writes nothing.

## Operational surface

The existing GitHub-hosted Ubuntu publisher uses its pinned Node and npm tools. Only the npm client uses the job's OIDC credentials. An explicit test registry on loopback exercises downloads with the same paths. No new workflow job, listener in production, token or package is needed.

## Integration contract

Require the advertised tarball URL to match the expected registry, package name and filename. Fetch anonymously without following redirects. Stream each complete response into SHA-512 with the prepared file size as its byte limit. Check status, length and digest without unpacking bytes. Bound each read and retry temporary registry unavailability without reissuing a write.

## Risks / Trade-offs

Reading all six files adds network traffic to the publisher. Keep successful downloads out of later retries. The runner can observe availability from its own location only. A failed download after the launcher is public requires verification on the original run and never authorizes replacement.
