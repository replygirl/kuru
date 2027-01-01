# Design

## Context

The cancellation race surrounds the entire review loop. A ready first pass can run the next pass without yielding to the session, channel or timer. Checking the settings once more at the end prevents a stale approval but leaves the second request in flight.

## Decisions

Wait for one assessment at a time, with cancellation taking priority on every pass. Keep one deadline for the whole review. Check elapsed time again under the same lock that orders the verdict and settings changes. Only an assessment that starts can invalidate the previous token total.

## Risks / Trade-offs

A request already handed to a service can incur a charge. Cancellation can prevent further requests and effects but cannot retract an accepted one. Retain the existing human fallback for live callers and the ordinary permission-required result after disconnection.
