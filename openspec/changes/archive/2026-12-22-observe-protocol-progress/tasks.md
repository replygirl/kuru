## 1. Observe wire progress

- [x] 1.1 Replace HTTP and web fetch totals with bounded setup and read inactivity, verified with loopback and resolver fixtures.
- [x] 1.2 Preserve MCP resumption, cancellation and no-replay behavior, verified by the recovery suite and a progressing HTTP response.
- [x] 1.3 Detect stalled stdio reads and writes while retaining side-message bounds, verified with controlled partial I/O and real peers.

## 2. Observe authorization state

- [x] 2.1 Separate callback admission and loopback silence, verified by accepted, invalid and absent callback fixtures.
- [x] 2.2 Honor issued device expiry and polling adjustments, verified by controlled-clock issuer and cancellation cases.
- [x] 2.3 Classify remaining waits and verify credential lock ownership, token and permission regressions.
- [x] 2.4 Require validation before callback state expiry and verify a late state on an already connected peer.

## 3. Publish guidance

- [x] 3.1 Document request behavior and limits, and verify the host and Windows-target connector checks, formatting, docs build and link check.
