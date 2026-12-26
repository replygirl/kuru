# Proposal

## Why

The loopback Slack fixture must check the exact ticket and absence of authorization on its WebSocket upgrade. The inferred handshake closure exposes a library-defined error response that trips the package's all-targets lint.

## What Changes

Use Tungstenite's specified callback directly in `packages/kuru-gateway/src/slack/tests.rs` and keep both assertions.

## Impact

Test-only change. No product behavior, dependencies, test count or live services change.
