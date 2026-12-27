# Proposal

## Why

The attachment privacy test searches serialized public UUIDs for the same four hexadecimal characters used by its private path. A matching identifier can fail the check without revealing any part of a review.

## What Changes

- Reproduce the collision using a public session identifier in `packages/kuru-runtime/src/control/review/tests.rs`. Check that a second client receives neither the private path nor a request for approval, including when the terminal chooses a one-time grant.

## Impact

The existing runtime test covers the same review decisions on every native platform. No application code, workflow, or test selection changes.
