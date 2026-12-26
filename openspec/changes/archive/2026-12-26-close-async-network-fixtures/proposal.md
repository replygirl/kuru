# Proposal

## Why

The gateway voice fixture must keep the entire test inside its closing scope. In the real CLI test a message created before startup also became stale during pairing, triggering the expected access rejection when setup took over three seconds.

## What Changes

- Move the local speech import under the closing scope and date the ordinary message at its first send after pairing. Keep the original timestamp and message ID on replay.

## Impact

Only `apps/kuru-tui/tests/support/gateway_session.rs` changes. Preserve the runtime grant cutoff, duplicate delivery checks and ownership audit.
