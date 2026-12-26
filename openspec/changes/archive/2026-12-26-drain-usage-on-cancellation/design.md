# Design

## Context

Cancellation drops the in-flight provider collection. That collection can be awaiting the very usage write which settlement needs to follow. The managed client treats abandoning a dispatched mutation as loss of proof, even if the service has already replied.

## Decisions

Keep the pending observation on the invocation's observer. The stream still awaits each one in order. On cancellation, release the stream and await the original ledger future before recording the outcome. All phases use the same ownership rule. Reissuing the observation could hide the lost reply or violate the client's uncertainty guard.

## Risks / Trade-offs

Waiting for the current write can delay settlement. Only one observation may be in flight and the existing managed-service progress and owner checks still bound it. The caller can stop inference immediately. A genuinely failed or uncertain write must remain an accounting error. No background writer or additional service operation is required.

## Operational surface

The host terminal uses the existing local private memory service and authenticated client. Tests run natively with the pinned bundled engine, temporary credentials and a loopback-only issuer on an ephemeral port. This change adds no listener, deployment role, credential, binary or connection. Existing service inactivity and ownership bounds still apply.
