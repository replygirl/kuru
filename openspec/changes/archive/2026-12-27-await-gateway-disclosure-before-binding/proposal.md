# Proposal

## Why

The Telegram fixture records a disclosure before the receiver saves its acknowledgement. Starting the audience review then can race the receiver for the access lock.

## What Changes

- In `apps/kuru-tui/tests/support/gateway_session/attached.rs`, wait for the next Telegram poll to confirm the guest update before starting the binding review.

## Impact

Only the existing attached terminal test waits for the confirmed offset. Product locks, timeouts and CI test selection stay unchanged.
