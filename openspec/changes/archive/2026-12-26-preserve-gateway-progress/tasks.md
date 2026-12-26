# Tasks

## 1. Transport recovery

- [x] 1.1 Demonstrate the current Telegram and Discord failures with local regression tests, then confirm they pass with the repairs.
- [x] 1.2 Keep slow audio uploads moving, enforce stable Telegram identity and topic checks, and classify temporary media failures. Verify with bounded HTTP fixtures, including stalled and mismatched replies.
- [x] 1.3 Reconnect Discord from its last dispatch with verified pending room identity and a prepared TLS configuration. Prove backlog recovery, invalidation and cancellation with local sockets.

## 2. Local status and integration

- [x] 2.1 Use one access lock for the local report and distinguish contention from broken delivery history in store tests.
- [x] 2.2 Explain recovery and media limits in the guides and verify the rendered documentation, foreground receiver scenarios and scoped build checks.
